/*
 * Copyright (c) 2025-2026 Pavel Vasin
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Lesser General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
 * GNU Lesser General Public License for more details.
 *
 * You should have received a copy of the GNU Lesser General Public License
 * along with this program. If not, see <https://www.gnu.org/licenses/>.
 */

use crate::endpoint::Endpoint;
use arc_swap::ArcSwap;
use blacknet_compat::{XDGDirectories, config::Network as Config};
use blacknet_io::file::replace;
use blacknet_log::{Error as LogError, LogManager, Logger, error, info, warn};
use core::fmt;
use std::{
    borrow::Cow,
    io::{Error as IoError, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufStream},
    net::TcpStream,
};

// https://spec.torproject.org/control-spec/

const FILE_NAME: &str = "private_key.tor";
const TRANSIENT_KEY: &str = "NEW:ED25519-V3";

pub struct TorController {
    logger: Logger,
    config: Arc<Config>,
    data_dir: PathBuf,
    private_key: ArcSwap<String>,
    endpoint: Endpoint,
}

impl TorController {
    pub fn new(
        dirs: &XDGDirectories,
        log_manager: &LogManager,
        config: Arc<Config>,
    ) -> Result<Self, Error> {
        let endpoint = match Endpoint::parse(&config.tor_control.host, config.tor_control.port) {
            Some(endpoint) => endpoint,
            None => return Err(Error::message("Can't parse config.tor_control_host")),
        };

        let data_dir = dirs.data().to_owned();
        let private_key = Self::read_private_key_or_transient(&data_dir);

        Ok(TorController {
            logger: log_manager.logger("TorController")?,
            config,
            data_dir,
            private_key: ArcSwap::new(Arc::new(private_key)),
            endpoint,
        })
    }

    pub async fn create_session(&self) -> Result<TorSession, Error> {
        let mut connection = TorConnection::new(self.logger.clone(), self.endpoint).await?;
        connection.authenticate().await?;
        //XXX port
        let private_key = self.private_key.load();
        let (service_id, new_key) = connection.add_onion(&private_key, self.config.port).await?;
        let local_endpoint = Endpoint::parse(&(service_id + ".onion"), self.config.port)
            .ok_or(Error::message("Failed to parse Onion Service ID"))?;
        if private_key.starts_with("NEW:") {
            if !new_key.is_empty() {
                self.save_private_key(new_key);
            } else {
                return Err(Error::message("Failed to get new private key"));
            }
        }
        info!(self.logger, "Created session");
        Ok(TorSession {
            logger: self.logger.clone(),
            endpoint: local_endpoint,
            connection,
        })
    }

    fn read_private_key_or_transient(data_dir: &Path) -> String {
        let file_path = data_dir.join(FILE_NAME);
        if let Ok(private_key) = std::fs::read_to_string(file_path)
            && private_key.starts_with("ED25519-V3:")
        {
            return private_key;
        }
        TRANSIENT_KEY.to_string()
    }

    fn save_private_key(&self, new_key: String) {
        let new_key = Arc::new(new_key);
        self.private_key.store(new_key.clone());
        info!(self.logger, "Saving Tor private key");
        if let Err(err) = replace(&self.data_dir, FILE_NAME, |buffered| {
            buffered.write_all(new_key.as_bytes())
        }) {
            error!(self.logger, "Can't write {FILE_NAME}: {err}");
        }
    }
}

pub struct TorSession {
    logger: Logger,
    endpoint: Endpoint,
    connection: TorConnection,
}

impl TorSession {
    pub const fn endpoint(&self) -> Endpoint {
        self.endpoint
    }

    pub async fn hung(&mut self) {
        if self.connection.read().await.is_ok() {
            warn!(self.logger, "Unknown Tor reply line");
        }
    }
}

struct TorConnection {
    _logger: Logger,
    stream: BufStream<TcpStream>,
}

impl TorConnection {
    async fn new(logger: Logger, endpoint: Endpoint) -> Result<Self, Error> {
        let endpoint = endpoint
            .to_rust()
            .ok_or(Error::message("Not TCP/IP endpoint"))?;
        let socket = TcpStream::connect(endpoint).await?;
        let stream = BufStream::new(socket);
        Ok(Self {
            _logger: logger,
            stream,
        })
    }

    async fn authenticate(&mut self) -> Result<(), Error> {
        //TODO safe cookie, hashed password
        let request = "PROTOCOLINFO\r\n";
        let reply_line = self.request(request).await?;
        if reply_line != "250-PROTOCOLINFO 1\r\n" {
            return Err(Error::message("Unknown Tor reply line"));
        }
        let auth_methods = self.read().await?;
        let Some(auth_methods) = auth_methods.strip_prefix("250-AUTH METHODS=") else {
            return Err(Error::message("Unknown Tor reply line"));
        };
        let version = self.read().await?;
        if !version.starts_with("250-VERSION") {
            return Err(Error::message("Unknown Tor reply line"));
        }
        let ok = self.read().await?;
        if ok != "250 OK\r\n" {
            return Err(Error::message("Unknown Tor reply line"));
        }

        let (auth_methods, tail) = auth_methods.split_once(' ').unwrap_or((auth_methods, ""));
        let auth_methods: Vec<&str> = auth_methods.split(',').collect();
        if auth_methods.contains(&"NULL") {
            self.authenticate_null().await
        } else if auth_methods.contains(&"COOKIE") {
            self.authenticate_cookie(tail).await
        } else {
            Err(Error::message("No known auth methods"))
        }
    }

    async fn authenticate_null(&mut self) -> Result<(), Error> {
        let request = "AUTHENTICATE\r\n";
        let reply_line = self.request(request).await?;
        if reply_line != "250 OK\r\n" {
            return Err(Error::message("Unknown Tor reply line"));
        }
        Ok(())
    }

    async fn authenticate_cookie(&mut self, cookie_file: &str) -> Result<(), Error> {
        let Some(cookie_file) = cookie_file.strip_prefix("COOKIEFILE=\"") else {
            return Err(Error::message("Unknown Tor reply line"));
        };
        let Some(cookie_file) = cookie_file.strip_suffix("\"\r\n") else {
            return Err(Error::message("Unknown Tor reply line"));
        };
        let cookie = std::fs::read(cookie_file)?;
        let request = format!("AUTHENTICATE {}\r\n", const_hex::display(cookie));
        let reply_line = self.request(&request).await?;
        if reply_line != "250 OK\r\n" {
            return Err(Error::message("Unknown Tor reply line"));
        }
        Ok(())
    }

    async fn add_onion(
        &mut self,
        private_key: &str,
        tor_port: u16,
    ) -> Result<(String, String), Error> {
        let request = format!("ADD_ONION {private_key} Port={tor_port}\r\n");
        self.write(&request).await?;
        let mut service_id = String::new();
        let mut new_key = String::new();
        loop {
            let reply_line = self.read().await?;
            if reply_line == "250 OK\r\n" {
                break;
            } else if reply_line.starts_with("250-ServiceID=") && reply_line.ends_with("\r\n") {
                reply_line[14..reply_line.len() - 2].clone_into(&mut service_id);
            } else if reply_line.starts_with("250-PrivateKey=") && reply_line.ends_with("\r\n") {
                reply_line[15..reply_line.len() - 2].clone_into(&mut new_key);
            } else if !reply_line.starts_with("250-") {
                return Err(Error::message("Unknown Tor reply line"));
            }
        }
        Ok((service_id, new_key))
    }

    async fn request(&mut self, request: &str) -> Result<String, Error> {
        self.write(request).await?;
        self.read().await
    }

    async fn write(&mut self, message: &str) -> Result<(), Error> {
        // debug!(self._logger, "-> {:?}", message);
        self.stream.write_all(message.as_bytes()).await?;
        self.stream.flush().await?;
        Ok(())
    }

    async fn read(&mut self) -> Result<String, Error> {
        let mut message = String::new();
        self.stream.read_line(&mut message).await?;
        // debug!(self._logger, "<- {:?}", message);
        Ok(message)
    }
}

#[derive(Debug)]
pub enum Error {
    Message(Cow<'static, str>),
    Io(IoError),
    Log(LogError),
}

impl Error {
    pub fn message<T>(msg: T) -> Self
    where
        T: Into<Cow<'static, str>>,
    {
        Error::Message(msg.into())
    }
}

impl From<IoError> for Error {
    fn from(err: IoError) -> Self {
        Error::Io(err)
    }
}

impl From<LogError> for Error {
    fn from(err: LogError) -> Self {
        Error::Log(err)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(msg) => f.write_str(msg),
            Self::Io(err) => write!(f, "{err}"),
            Self::Log(err) => write!(f, "{err}"),
        }
    }
}

impl core::error::Error for Error {}
