use crate::dag::{MembershipAction, NodeId};

pub trait MlsInterface {
    fn apply_commit(&mut self, action: MembershipAction, target: NodeId);
    fn self_update(&mut self);
}

pub struct MlsMock {
    pub applied_actions: Vec<(MembershipAction, NodeId)>,
    pub self_updates: u32,
}

impl MlsMock {
    pub fn new() -> Self {
        Self {
            applied_actions: Vec::new(),
            self_updates: 0,
        }
    }
}

impl MlsInterface for MlsMock {
    fn apply_commit(&mut self, action: MembershipAction, target: NodeId) {
        self.applied_actions.push((action, target));
    }

    fn self_update(&mut self) {
        self.self_updates += 1;
    }
}

#[test]
fn test_mls_mock() {
    let mut mock = MlsMock::new();
    mock.apply_commit(MembershipAction::Add, 1);
    mock.self_update();
    assert_eq!(mock.applied_actions.len(), 1);
    assert_eq!(mock.self_updates, 1);
}