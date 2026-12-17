//! Name registry. Maps human-readable names to addresses (and back), so
//! members and the DAO itself can be referenced by name on-chain.

use soroban_sdk::{Address, Env, String};

use crate::error::Error;
use crate::storage::{self, DataKey};
use crate::types::{NAME_MAX_LEN, NAME_MIN_LEN};
use crate::util;

// `env.events().publish` is deprecated in soroban-sdk in favour of
// `#[contractevent]`, but migration is a coordinated, breaking wire-format
// change (#85).  Suppress per-function so unrelated deprecations still surface.
#[allow(deprecated)]
pub fn register_name(env: &Env, owner: Address, name: String) -> Result<(), Error> {
    util::require_initialized(env)?;
    util::require_not_paused(env)?;
    util::auth_member(env, &owner)?;

    // Validate length bounds.
    let len = name.len();
    if !(NAME_MIN_LEN..=NAME_MAX_LEN).contains(&len) {
        return Err(Error::InvalidName);
    }

    // Validate charset: ASCII lowercase alphanumeric, '-', '_'.
    // No leading or trailing '-' or '_'.
    let mut buf = [0u8; 64];
    let len_usize = len as usize;
    name.copy_into_slice(&mut buf[..len_usize]);
    let first = buf[0];
    let last = buf[len_usize - 1];
    if first == b'-' || first == b'_' || last == b'-' || last == b'_' {
        return Err(Error::InvalidName);
    }
    for &b in buf.iter().take(len_usize) {
        let valid = b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_';
        if !valid {
            return Err(Error::InvalidName);
        }
    }

    if let Some(existing) = storage::get_name_owner(env, &name) {
        if existing != owner {
            return Err(Error::NameTaken);
        }
    }

    // Free any name this owner held previously so lookups stay 1:1.
    if let Some(old) = storage::get_name_of(env, &owner) {
        if old != name {
            env.storage()
                .persistent()
                .remove(&DataKey::Name(old.clone()));
            // Announce the release so the set of free names is
            // reconstructable from the event log alone (issue #124).
            env.events()
                .publish((crate::events::NAME_REL,), (old, owner.clone()));
        }
    }

    storage::set_name(env, &name, &owner);
    env.events()
        .publish((crate::events::NAME_REG,), (name, owner));
    Ok(())
}

pub fn resolve_name(env: &Env, name: String) -> Result<Option<Address>, Error> {
    util::require_initialized(env)?;
    Ok(storage::get_name_owner(env, &name))
}

pub fn name_of(env: &Env, owner: Address) -> Result<Option<String>, Error> {
    util::require_initialized(env)?;
    Ok(storage::get_name_of(env, &owner))
}

/// Gives up `owner`'s registered name without claiming a replacement or
/// leaving the DAO (#458). Emits the same `name_rel` event as the
/// release-on-rename and release-on-exit paths, so the set of free names
/// stays reconstructable from the event log (#124).
#[allow(deprecated)]
pub fn release_name(env: &Env, owner: Address) -> Result<(), Error> {
    util::require_initialized(env)?;
    util::require_not_paused(env)?;
    owner.require_auth();

    let name = storage::get_name_of(env, &owner).ok_or(Error::NameNotFound)?;
    env.storage()
        .persistent()
        .remove(&DataKey::Name(name.clone()));
    env.storage()
        .persistent()
        .remove(&DataKey::NameOf(owner.clone()));
    env.events()
        .publish((crate::events::NAME_REL,), (name, owner));
    Ok(())
}

/// Rejects registration when `address` is already recorded as an active member
/// so a duplicate registration cannot reset stake or loan linkage (#770).
pub fn ensure_not_already_registered(env: &Env, address: &Address) -> Result<(), Error> {
    if let Some(member) = storage::get_member(env, address) {
        if member.status == crate::types::MemberStatus::ActiveMember {
            return Err(Error::AlreadyMember);
        }
    }
    Ok(())
}

/// Transfers a registered name directly from `from` to `to` (both active
/// members) atomically so the name is never left unclaimed in between (#756).
#[allow(deprecated)]
pub fn transfer_name(env: &Env, from: Address, to: Address) -> Result<(), Error> {
    util::require_initialized(env)?;
    util::require_not_paused(env)?;
    util::auth_member(env, &from)?;
    if from == to {
        return Err(Error::InvalidName);
    }
    let to_member = storage::get_member(env, &to).ok_or(Error::NotMember)?;
    if to_member.status != crate::types::MemberStatus::ActiveMember {
        return Err(Error::MemberNotActive);
    }
    let name = storage::get_name_of(env, &from).ok_or(Error::NameNotFound)?;
    if storage::get_name_of(env, &to).is_some() {
        return Err(Error::NameTaken);
    }
    env.storage()
        .persistent()
        .remove(&DataKey::NameOf(from.clone()));
    storage::set_name(env, &name, &to);
    env.events().publish((crate::events::NAME_REL,), (name.clone(), from));
    env.events().publish((crate::events::NAME_REG,), (name, to));
    Ok(())
}
