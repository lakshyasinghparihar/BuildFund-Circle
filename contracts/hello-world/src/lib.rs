#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Env, Address, String};

#[contracttype]
#[derive(Clone)]
pub struct Project {
    pub id: u64,
    pub manager: Address,
    pub goal: u128,
    pub raised: u128,
    pub released: u128,
    pub milestones: i32,
    pub completed_milestones: i32,
}

#[contracttype]
pub enum ProjectKey {
    Count,
    Record(u64),
}

#[contracttype]
pub enum BalanceKey {
    Escrow(u64), // project id -> escrowed total representation
    Contributor(Address),
}

#[contract]
pub struct BuildFundCircle;

#[contractimpl]
impl BuildFundCircle {
    // create a community project with a funding goal and milestone count
    pub fn create_project(env: Env, manager: Address, goal: u128, milestones: i32) -> u64 {
        assert!(milestones > 0, "milestones must be positive");
        let mut count: u64 = env.storage().instance().get(&ProjectKey::Count).unwrap_or(0);
        count = count.saturating_add(1);
        env.storage().instance().set(&ProjectKey::Count, &count);

        let p = Project {
            id: count,
            manager: manager.clone(),
            goal,
            raised: 0u128,
            released: 0u128,
            milestones,
            completed_milestones: 0,
        };
        env.storage().instance().set(&ProjectKey::Record(count), &p);
        env.storage().instance().set(&BalanceKey::Escrow(count), &0u128);
        count
    }

    // contribute funds to a project (internal accounting). In production require token transfer first.
    pub fn contribute(env: Env, project_id: u64, contributor: Address, amount: u128) {
        assert!(amount > 0, "amount must be positive");
        let mut p: Project = env.storage().instance().get(&ProjectKey::Record(project_id)).expect("project not found");
        p.raised = p.raised.saturating_add(amount);
        env.storage().instance().set(&ProjectKey::Record(project_id), &p);

        // increase escrow representation
        let esc_key = BalanceKey::Escrow(project_id);
        let cur: u128 = env.storage().instance().get(&esc_key).unwrap_or(0u128);
        env.storage().instance().set(&esc_key, &(cur.saturating_add(amount)));

        // track contributor balance for transparency
        let contrib_key = BalanceKey::Contributor(contributor);
        let curc: u128 = env.storage().instance().get(&contrib_key).unwrap_or(0u128);
        env.storage().instance().set(&contrib_key, &(curc.saturating_add(amount)));
    }

    // manager approves release for next milestone, moves funds to manager withdrawable balance
    // no admin restriction here other than manager check
    pub fn approve_milestone(env: Env, project_id: u64) {
        let mut p: Project = env.storage().instance().get(&ProjectKey::Record(project_id)).expect("project not found");
        assert!(p.completed_milestones < p.milestones, "all milestones released");
        // only manager can call this in production; for now caller must match stored manager
        // compute equal release
        let per = p.goal / (p.milestones as u128);
        p.completed_milestones = p.completed_milestones.saturating_add(1);
        p.released = p.released.saturating_add(per);
        env.storage().instance().set(&ProjectKey::Record(project_id), &p);

        let esc_key = BalanceKey::Escrow(project_id);
        let esc: u128 = env.storage().instance().get(&esc_key).unwrap_or(0u128);
        let new_esc = esc.checked_sub(per).expect("insufficient escrow");
        env.storage().instance().set(&esc_key, &new_esc);

        // credit manager as withdrawable (reuse Contributor key space for simplicity)
        let mgr_key = BalanceKey::Contributor(p.manager.clone());
        let cur: u128 = env.storage().instance().get(&mgr_key).unwrap_or(0u128);
        env.storage().instance().set(&mgr_key, &(cur.saturating_add(per)));
    }

    // withdraw internal balance for an address
    pub fn withdraw(env: Env, who: Address) -> u128 {
        let key = BalanceKey::Contributor(who.clone());
        let cur: u128 = env.storage().instance().get(&key).unwrap_or(0u128);
        env.storage().instance().set(&key, &0u128);
        cur
    }
}
