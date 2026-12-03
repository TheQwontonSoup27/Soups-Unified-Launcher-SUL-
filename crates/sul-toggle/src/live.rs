//! The live handle: the answer a running program reads, and the one atomic step that replaces it.
//!
//! A [`Snapshot`] is immutable. [`Toggles::snapshot`] and [`Toggles::is_on`] read the current one without taking a lock
//! (`arc-swap`, Ch. 13: "wait-free config/feature-flag hot-reload with zero RwLock read contention"); [`Toggles::reload`]
//! resolves a configuration and, if it is not rejected, swaps the new snapshot in. A reader therefore sees the old answer or
//! the new one, never a mixture, and a snapshot a thread already holds does not change under it.
//!
//! * **Nothing is on before the first load.** A new [`Toggles`] answers `false` to everything ([`Reason::NotLoaded`]).
//! * **A rejected configuration changes nothing.** The running program keeps the last answer that was accepted, and the
//!   caller gets the report ([`Rejected`]) to show. On the first load that means nothing is on and startup aborts; on a
//!   later reload (the file changed while the program runs) it means a typo in the file cannot switch features off or on.
//! * **Reloads are serialised** by the only lock in the crate, which readers never touch, so generations are in the order the
//!   calls were made.
//!
//! This crate does no I/O: the file watcher, reading `config.toml`, the signature check on it (Ch. 14 §14.14.24) and the
//! approvals store are the caller's.

use crate::registry::{Registry, RegistryError, Toggle, ToggleId};
use crate::resolve::{Approvals, Resolution, State, resolve};
use arc_swap::ArcSwap;
use parking_lot::Mutex;
use std::sync::Arc;
use sul_compat::{Config, Context};
use sul_ipc_types::ReleaseClass;

/// What every toggle is at one moment. Immutable.
#[derive(Debug)]
pub struct Snapshot {
    registry: Arc<Registry>,
    states: Box<[State]>,
    generation: u64,
}

impl Snapshot {
    /// How many configurations have been accepted: 0 before the first load.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Whether the toggle is on. `false` for an id from another registry.
    pub fn on(&self, id: ToggleId) -> bool {
        self.state(id).is_some_and(|state| state.on)
    }

    /// The toggle's state. `None` for an id from another registry.
    pub fn state(&self, id: ToggleId) -> Option<State> {
        self.registry.get(id)?;
        self.states.get(id.index as usize).copied()
    }

    /// Whether the toggle at `path` is on. `false` for a path the registry does not have: an unknown toggle is never on.
    pub fn is_on(&self, path: &str) -> bool {
        self.registry.id(path).is_some_and(|id| self.on(id))
    }

    /// The state of the toggle at `path`, if the registry has it.
    pub fn state_of(&self, path: &str) -> Option<State> {
        self.state(self.registry.id(path)?)
    }

    /// Every toggle with its state, in path order.
    pub fn iter(&self) -> impl Iterator<Item = (&Toggle, State)> {
        self.registry.iter().zip(self.states.iter().copied())
    }
}

/// A configuration that was accepted and is now what [`Toggles::snapshot`] returns.
#[derive(Debug, Clone)]
pub struct Applied {
    pub generation: u64,
    pub resolution: Resolution,
}

/// A configuration that was rejected: the running answer is unchanged.
#[derive(Debug, Clone)]
pub struct Rejected {
    /// The generation that is still live.
    pub kept_generation: u64,
    /// Boxed: a resolution is large and a rejection is the path nobody wants to pay for.
    pub resolution: Box<Resolution>,
}

/// The toggles of a running program.
#[derive(Debug)]
pub struct Toggles {
    registry: Arc<Registry>,
    installed: ReleaseClass,
    live: ArcSwap<Snapshot>,
    /// Held while a reload resolves and swaps. Holds the generation of the live snapshot.
    writer: Mutex<u64>,
}

impl Toggles {
    /// A handle for `registry` on a binary of release class `installed` (the class the binary was built as, not a file's
    /// claim). Everything is off until [`Toggles::reload`] accepts a configuration.
    pub fn new(registry: Registry, installed: ReleaseClass) -> Self {
        let registry = Arc::new(registry);
        let initial = Snapshot {
            registry: Arc::clone(&registry),
            states: vec![State::OFF; registry.len()].into_boxed_slice(),
            generation: 0,
        };
        Self {
            registry,
            installed,
            live: ArcSwap::from_pointee(initial),
            writer: Mutex::new(0),
        }
    }

    /// A handle for the registry this binary ships.
    pub fn builtin(installed: ReleaseClass) -> Result<Self, RegistryError> {
        Ok(Self::new(Registry::builtin()?, installed))
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn installed(&self) -> ReleaseClass {
        self.installed
    }

    pub fn id(&self, path: &str) -> Option<ToggleId> {
        self.registry.id(path)
    }

    /// The current answer. Cheap and wait-free; keep it for as long as a consistent view is needed.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.live.load_full()
    }

    /// Whether the toggle at `path` is on now. `false` for an unknown path.
    pub fn is_on(&self, path: &str) -> bool {
        self.live.load().is_on(path)
    }

    /// What `config` would come to, without applying it. Nothing changes; use it to preview or to check a file.
    pub fn resolve(&self, config: &Config, context: &Context, approvals: &Approvals) -> Resolution {
        resolve(&self.registry, self.installed, config, context, approvals)
    }

    /// Resolves `config` and, unless the validator or this crate rejects it, makes the result the live answer in one step.
    /// A configuration that needs a Tier 1 confirmation is accepted with those toggles off: the caller shows the modal and
    /// reloads with the approval.
    pub fn reload(
        &self,
        config: &Config,
        context: &Context,
        approvals: &Approvals,
    ) -> Result<Applied, Rejected> {
        let mut generation = self.writer.lock();
        let resolution = resolve(&self.registry, self.installed, config, context, approvals);
        if resolution.aborts() {
            return Err(Rejected {
                kept_generation: *generation,
                resolution: Box::new(resolution),
            });
        }
        *generation += 1;
        self.live.store(Arc::new(Snapshot {
            registry: Arc::clone(&self.registry),
            states: resolution.states.clone().into_boxed_slice(),
            generation: *generation,
        }));
        Ok(Applied {
            generation: *generation,
            resolution,
        })
    }
}
