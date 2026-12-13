use uuid::Uuid;

use crate::model::{Actor, Role, VersionStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ReportCreate,
    VersionAdd,
    VersionWithdraw,
    VersionReview,
    VersionRead,
    TeamView,
    HrView,
    HrUsersManage,
    HrDepartmentsManage,
}

#[derive(Debug, Default, Clone)]
pub struct Target {
    pub owner_id: Option<Uuid>,
    pub owner_manager_id: Option<Uuid>,
    pub status: Option<VersionStatus>,
    pub member_manager_id: Option<Uuid>,
}

/// Single source of truth for authorization. Pure: callers load the target fields first.
/// A `None` target field never matches, so missing data never grants access.
pub fn can(actor: &Actor, action: Action, target: &Target) -> bool {
    if !actor.active {
        return false;
    }
    let is_hr = actor.role == Role::Hr;
    let is_owner = target.owner_id == Some(actor.id);
    let is_owner_manager = target.owner_manager_id == Some(actor.id);
    match action {
        Action::ReportCreate => true,
        Action::VersionAdd | Action::VersionWithdraw => is_owner,
        Action::VersionReview => is_owner_manager && target.status == Some(VersionStatus::Pending),
        Action::VersionRead => {
            is_owner
                || is_owner_manager
                || (is_hr && target.status == Some(VersionStatus::Confirmed))
        }
        Action::TeamView => target.member_manager_id == Some(actor.id),
        Action::HrView | Action::HrUsersManage | Action::HrDepartmentsManage => is_hr,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE: u128 = 1; // employee, owner of the version
    const BOB: u128 = 2; // direct manager of Alice
    const CAROL: u128 = 3; // HR
    const DAN: u128 = 4; // unrelated employee

    const ALL_ACTIONS: [Action; 9] = [
        Action::ReportCreate,
        Action::VersionAdd,
        Action::VersionWithdraw,
        Action::VersionReview,
        Action::VersionRead,
        Action::TeamView,
        Action::HrView,
        Action::HrUsersManage,
        Action::HrDepartmentsManage,
    ];

    const ALL_STATUSES: [VersionStatus; 4] = [
        VersionStatus::Pending,
        VersionStatus::Confirmed,
        VersionStatus::Rejected,
        VersionStatus::Withdrawn,
    ];

    fn actor(id: u128, role: Role, active: bool) -> Actor {
        Actor { id: Uuid::from_u128(id), role, active }
    }

    fn uid(n: u128) -> Option<Uuid> {
        Some(Uuid::from_u128(n))
    }

    #[test]
    fn inactive_actor_denied_everything() {
        // Inactive HR actor who is also owner, manager and team manager of the target.
        let a = actor(CAROL, Role::Hr, false);
        let t = Target {
            owner_id: uid(CAROL),
            owner_manager_id: uid(CAROL),
            status: Some(VersionStatus::Pending),
            member_manager_id: uid(CAROL),
        };
        for action in ALL_ACTIONS {
            assert!(!can(&a, action, &t), "inactive actor allowed {action:?}");
        }
    }

    #[test]
    fn owner_can_add_and_withdraw_own() {
        let a = actor(ALICE, Role::Employee, true);
        let t = Target { owner_id: uid(ALICE), ..Default::default() };
        assert!(can(&a, Action::VersionAdd, &t));
        assert!(can(&a, Action::VersionWithdraw, &t));
    }

    #[test]
    fn non_owner_cannot_withdraw() {
        let a = actor(DAN, Role::Employee, true);
        let t = Target { owner_id: uid(ALICE), ..Default::default() };
        assert!(!can(&a, Action::VersionWithdraw, &t));
        assert!(!can(&a, Action::VersionAdd, &t));
    }

    #[test]
    fn direct_manager_can_review_pending() {
        let a = actor(BOB, Role::Employee, true);
        let t = Target {
            owner_id: uid(ALICE),
            owner_manager_id: uid(BOB),
            status: Some(VersionStatus::Pending),
            ..Default::default()
        };
        assert!(can(&a, Action::VersionReview, &t));
    }

    #[test]
    fn direct_manager_cannot_review_confirmed() {
        let a = actor(BOB, Role::Employee, true);
        let t = Target {
            owner_id: uid(ALICE),
            owner_manager_id: uid(BOB),
            status: Some(VersionStatus::Confirmed),
            ..Default::default()
        };
        assert!(!can(&a, Action::VersionReview, &t));
    }

    #[test]
    fn hr_not_manager_cannot_review() {
        let a = actor(CAROL, Role::Hr, true);
        let t = Target {
            owner_id: uid(ALICE),
            owner_manager_id: uid(BOB),
            status: Some(VersionStatus::Pending),
            ..Default::default()
        };
        assert!(!can(&a, Action::VersionReview, &t));
    }

    #[test]
    fn owner_can_read_any_status() {
        let a = actor(ALICE, Role::Employee, true);
        for status in ALL_STATUSES {
            let t = Target { owner_id: uid(ALICE), status: Some(status), ..Default::default() };
            assert!(can(&a, Action::VersionRead, &t), "owner denied read of {status:?}");
        }
    }

    #[test]
    fn direct_manager_can_read_any_status() {
        let a = actor(BOB, Role::Employee, true);
        for status in ALL_STATUSES {
            let t = Target {
                owner_id: uid(ALICE),
                owner_manager_id: uid(BOB),
                status: Some(status),
                ..Default::default()
            };
            assert!(can(&a, Action::VersionRead, &t), "manager denied read of {status:?}");
        }
    }

    #[test]
    fn hr_can_read_confirmed() {
        let a = actor(CAROL, Role::Hr, true);
        let t = Target {
            owner_id: uid(ALICE),
            owner_manager_id: uid(BOB),
            status: Some(VersionStatus::Confirmed),
            ..Default::default()
        };
        assert!(can(&a, Action::VersionRead, &t));
    }

    #[test]
    fn hr_cannot_read_pending_rejected_withdrawn() {
        let a = actor(CAROL, Role::Hr, true);
        for status in [VersionStatus::Pending, VersionStatus::Rejected, VersionStatus::Withdrawn] {
            let t = Target {
                owner_id: uid(ALICE),
                owner_manager_id: uid(BOB),
                status: Some(status),
                ..Default::default()
            };
            assert!(!can(&a, Action::VersionRead, &t), "HR allowed read of {status:?}");
        }
    }

    #[test]
    fn other_employee_cannot_read_confirmed() {
        let a = actor(DAN, Role::Employee, true);
        let t = Target {
            owner_id: uid(ALICE),
            owner_manager_id: uid(BOB),
            status: Some(VersionStatus::Confirmed),
            ..Default::default()
        };
        assert!(!can(&a, Action::VersionRead, &t));
    }

    #[test]
    fn team_view_only_for_direct_manager() {
        let t = Target { member_manager_id: uid(BOB), ..Default::default() };
        assert!(can(&actor(BOB, Role::Employee, true), Action::TeamView, &t));
        assert!(!can(&actor(DAN, Role::Employee, true), Action::TeamView, &t));
        assert!(!can(&actor(CAROL, Role::Hr, true), Action::TeamView, &t));
    }

    #[test]
    fn employee_cannot_use_hr_actions() {
        let a = actor(ALICE, Role::Employee, true);
        let t = Target::default();
        assert!(!can(&a, Action::HrView, &t));
        assert!(!can(&a, Action::HrUsersManage, &t));
        assert!(!can(&a, Action::HrDepartmentsManage, &t));
    }

    #[test]
    fn hr_can_use_hr_actions() {
        let a = actor(CAROL, Role::Hr, true);
        let t = Target::default();
        assert!(can(&a, Action::HrView, &t));
        assert!(can(&a, Action::HrUsersManage, &t));
        assert!(can(&a, Action::HrDepartmentsManage, &t));
    }
}
