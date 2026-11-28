/*
 * Copyright (c) 2018-2026 Pavel Vasin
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

use crate::{
    blockfetcher::Notifier as BlockNotifier,
    db::{CoinDB, Snapshot, State as CoinDBState},
    node::Node,
    wallet::{Error as WalletError, WalletDB},
};
use blacknet_kernel::{
    amount::Amount,
    blake2b::Hash256,
    block::Block,
    ed25519::{PublicKey, SecretKey},
    proofofstake::{MAX_DIFFICULTY, target_block_time, time_slot, verify},
};
use blacknet_log::{Error as LogError, LogManager, Logger, error, info, warn};
use blacknet_time::{Milliseconds, Seconds, SystemClock};
use core::fmt;
use std::sync::{Arc, Mutex};
use tokio::{
    runtime::{Handle, Runtime},
    task::{AbortHandle, JoinHandle},
    time::sleep,
};

pub struct Staker {
    logger: Logger,
    inner: Mutex<Inner>,
    node: Arc<Node>,
    runtime: Handle,
}

impl Staker {
    pub fn new(
        log_manager: &LogManager,
        runtime: &Runtime,
        node: Arc<Node>,
        wallet_db: &WalletDB,
    ) -> Result<Arc<Self>, LogError> {
        let logger = log_manager.logger("Staker")?;
        let staker = Arc::new(Self {
            logger: logger.clone(),
            inner: Mutex::new(Inner::new(logger)),
            node,
            runtime: runtime.handle().clone(),
        });

        let wallets = wallet_db.wallets();
        for (name, wallet) in wallets.iter() {
            match wallet.is_staking() {
                Ok(true) => match (wallet.public_key(), wallet.secret_key()) {
                    (Some(public_key), Ok(secret_key)) => {
                        staker.start_staking(&public_key, Arc::new(secret_key));
                    }
                    (
                        _,
                        Err(WalletError::QueryReturnedNoRows)
                        | Err(WalletError::InvalidColumnType(..)),
                    ) => continue,
                    (_, Err(err)) => error!(staker.logger, "{name} {err}"),
                    (None, Ok(_)) => error!(staker.logger, "{name} missing public key"),
                },
                Ok(false) => continue,
                Err(err) => error!(staker.logger, "{name} {err}"),
            }
        }

        runtime.spawn(Staker::block_observer(
            staker.clone(),
            staker.node.block_fetcher().subscribe(),
        ));

        Ok(staker)
    }

    pub fn start_staking(
        self: &Arc<Self>,
        public_key: &PublicKey,
        secret_key: Arc<SecretKey>,
    ) -> bool {
        let mut inner = self.inner.lock().unwrap();

        if inner
            .holders
            .iter()
            .any(|holder| holder.public_key == *public_key)
        {
            info!(self.logger, "Stakeholder is already active");
            return false;
        }

        let mut holder = Holder::new(*public_key, secret_key);
        let coin_db = self.node.coin_db();
        let (ref state, ref snapshot) = **coin_db.state().load();
        holder.update(coin_db, state, snapshot);
        if holder.stake == Amount::ZERO {
            warn!(self.logger, "Stakeholder has zero active balance");
        }

        if inner.holders.is_empty() {
            inner.worker = Some(self.runtime.spawn(self.clone().run()));
            inner.set_status(Status::Started);
        }
        inner.holders.push(holder);
        true
    }

    pub fn stop_staking(&self, public_key: &PublicKey) -> bool {
        let mut inner = self.inner.lock().unwrap();

        if let Some(idx) = inner
            .holders
            .iter()
            .position(|holder| holder.public_key == *public_key)
        {
            inner.holders.swap_remove(idx);
        } else {
            info!(self.logger, "Stakeholder is not active");
            return false;
        }

        if inner.holders.is_empty() {
            inner.worker.as_ref().expect("worker").abort();
            inner.worker = None;
            inner.waiter = None;
            inner.set_status(Status::Stopped);
        }
        true
    }

    pub fn is_staking(&self, public_key: &PublicKey) -> bool {
        let inner = self.inner.lock().unwrap();
        inner
            .holders
            .iter()
            .any(|holder| holder.public_key == *public_key)
    }

    pub fn stats(&self, public_key: &Option<PublicKey>) -> StakerStats {
        let mut stats = StakerStats::new();
        let inner = self.inner.lock().unwrap();

        if let Some(public_key) = public_key {
            if let Some(holder) = inner
                .holders
                .iter()
                .find(|holder| holder.public_key == *public_key)
            {
                stats.status = inner.status;
                stats.staking_accounts = 1;
                stats.hash_rate += holder.hash_rate();
                stats.weight += holder.stake;
            }
        } else {
            stats.status = inner.status;
            stats.staking_accounts = inner.holders.len() as u32;
            for holder in &inner.holders {
                stats.hash_rate += holder.hash_rate();
                stats.weight += holder.stake;
            }
        }

        let (ref state, _) = **self.node.coin_db().state().load();
        let pos_version = state.pos_version();
        let k = (MAX_DIFFICULTY / state.difficulty()).as_limbs()[0];
        let target_block_time = target_block_time(pos_version).value() as u64;
        let time_slot = time_slot(pos_version).value() as u64;
        stats.network_weight = Amount::new(k / target_block_time * time_slot);
        stats.expected_time = if stats.weight != Amount::ZERO {
            Seconds::new((stats.network_weight * target_block_time / stats.weight) as i64)
        } else {
            Seconds::ZERO
        };
        stats
    }

    async fn run(self: Arc<Self>) {
        loop {
            let enter_time = SystemClock::secs();
            let (ref state, _) = **self.node.coin_db().state().load();
            let pos_time_slot = time_slot(state.pos_version());
            let next_time_slot = enter_time - enter_time % pos_time_slot + pos_time_slot;
            let d = next_time_slot.to_millis() - SystemClock::millis();
            if d > Milliseconds::ZERO {
                let waiter = self.runtime.spawn(sleep(d.try_into().unwrap()));
                self.inner.lock().unwrap().waiter = Some(waiter.abort_handle());
                let _ = waiter.await;
            }

            let Some((mut block, signer)) = self.search() else {
                continue;
            };
            self.node.tx_pool().read().unwrap().fill(&mut block);
            let (hash, bytes) = block.sign(&signer);
            info!(self.logger, "Staked {hash}");
            if self.node.broadcast_block(hash, bytes.into()).await {
                continue;
            } else {
                let (ref state, _) = **self.node.coin_db().state().load();
                if block.time() <= state.block_time() {
                    continue;
                }
                if block.is_empty() {
                    continue;
                }
                block.clear();
                if self.node.tx_pool().write().unwrap().check().is_err() {
                    self.node.tx_pool().read().unwrap().fill(&mut block);
                    if !block.is_empty() {
                        let (hash, bytes) = block.sign(&signer);
                        warn!(self.logger, "Retry {hash}");
                        if self.node.broadcast_block(hash, bytes.into()).await {
                            continue;
                        } else {
                            block.clear()
                        }
                    }
                }
                let (hash, bytes) = block.sign(&signer);
                warn!(self.logger, "Empty {hash}");
                self.node.broadcast_block(hash, bytes.into()).await;
            }
        }
    }

    fn search(&self) -> Option<(Block, Arc<SecretKey>)> {
        let mut inner = self.inner.lock().unwrap();

        if self.node.mode().requires_network() {
            if !self.node.is_online() {
                inner.set_status(Status::AwaitingOnline);
                return None;
            }
            if self.node.is_initial_synchronization() {
                inner.set_status(Status::AwaitingSync);
                return None;
            }
        }

        inner.set_status(Status::Staking);

        let (ref state, ref snapshot) = **self.node.coin_db().state().load();
        let curr_time = SystemClock::secs();
        let curr_time_slot = curr_time - curr_time % time_slot(state.pos_version());
        if curr_time_slot <= state.block_time() {
            return None;
        }

        for holder in &mut inner.holders {
            if holder.last_block != state.block_hash() {
                holder.update(self.node.coin_db(), state, snapshot);
            }
            holder.hash_counter += 1;
            let pos_version = state.pos_version();
            if verify(
                pos_version,
                curr_time_slot,
                holder.public_key,
                state.nxtrng(),
                state.difficulty(),
                state.block_time(),
                holder.stake,
            )
            .is_ok()
            {
                return Some((
                    Block::new(state.block_hash(), curr_time_slot, holder.public_key),
                    holder.secret_key.clone(),
                ));
            }
        }

        None
    }

    async fn block_observer(self: Arc<Self>, mut block_notifier: BlockNotifier) {
        while block_notifier.recv().await.is_some() {
            if let Some(waiter) = self.inner.lock().unwrap().waiter.take() {
                waiter.abort()
            }
        }
    }
}

impl Drop for Staker {
    fn drop(&mut self) {
        let mut inner = self.inner.lock().unwrap();
        inner.set_status(Status::Terminating);
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Status {
    Initializing,
    Terminating,
    AwaitingOnline,
    AwaitingSync,
    Staking,
    Started,
    Stopped,
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Initializing => f.write_str("Initializing staker"),
            Self::Terminating => f.write_str("Terminating staker"),
            Self::AwaitingOnline => f.write_str("Awaiting to get online"),
            Self::AwaitingSync => f.write_str("Awaiting to get synchronized"),
            Self::Staking => f.write_str("Staking"),
            Self::Started => f.write_str("Started staker"),
            Self::Stopped => f.write_str("Stopped staker"),
        }
    }
}

struct Inner {
    logger: Logger,
    status: Status,
    holders: Vec<Holder>,
    waiter: Option<AbortHandle>,
    worker: Option<JoinHandle<()>>,
}

impl Inner {
    const fn new(logger: Logger) -> Self {
        Self {
            logger,
            status: Status::Initializing,
            holders: Vec::new(),
            waiter: None,
            worker: None,
        }
    }

    fn set_status(&mut self, status: Status) {
        if self.status == status {
            return;
        }
        self.status = status;
        info!(self.logger, "{status}");
    }
}

struct Holder {
    public_key: PublicKey,
    secret_key: Arc<SecretKey>,
    start_time: Seconds,
    hash_counter: u64,
    last_block: Hash256,
    stake: Amount,
}

impl Holder {
    fn new(public_key: PublicKey, secret_key: Arc<SecretKey>) -> Self {
        Self {
            public_key,
            secret_key,
            start_time: SystemClock::secs(),
            hash_counter: 0,
            last_block: Hash256::ZERO,
            stake: Amount::ZERO,
        }
    }

    fn hash_rate(&self) -> f64 {
        let time = SystemClock::secs() - self.start_time;
        if time != Seconds::ZERO {
            self.hash_counter as f64 / time.value() as f64
        } else {
            0.0
        }
    }

    fn update(&mut self, coin_db: &CoinDB, state: &CoinDBState, snapshot: &Snapshot) {
        self.last_block = state.block_hash();
        self.stake = snapshot
            .get(coin_db.accounts(), self.public_key)
            .map(|account| account.staking_balance(state.height()))
            .unwrap_or(Amount::ZERO);
    }
}

pub struct StakerStats {
    status: Status,
    staking_accounts: u32,
    hash_rate: f64,
    weight: Amount,
    network_weight: Amount,
    expected_time: Seconds,
}

impl StakerStats {
    const fn new() -> Self {
        Self {
            status: Status::Initializing,
            staking_accounts: 0,
            hash_rate: 0.0,
            weight: Amount::ZERO,
            network_weight: Amount::ZERO,
            expected_time: Seconds::ZERO,
        }
    }

    pub const fn status(&self) -> Status {
        self.status
    }

    pub const fn staking_accounts(&self) -> u32 {
        self.staking_accounts
    }

    pub const fn hash_rate(&self) -> f64 {
        self.hash_rate
    }

    pub const fn weight(&self) -> Amount {
        self.weight
    }

    pub const fn network_weight(&self) -> Amount {
        self.network_weight
    }

    pub const fn expected_time(&self) -> Seconds {
        self.expected_time
    }
}
