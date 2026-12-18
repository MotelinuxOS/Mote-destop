//! Changes to the workspace set are published together on the protocol's done event.
use super::{Host, Q};
use crate::panel::Workspace;
use wayland_client::{Connection, Dispatch, Proxy, WEnum};
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1::{self as group, ExtWorkspaceGroupHandleV1 as Group},
    ext_workspace_handle_v1::{self as workspace, ExtWorkspaceHandleV1 as Handle},
    ext_workspace_manager_v1::{self as manager, ExtWorkspaceManagerV1 as Manager},
};
#[derive(Default)]
pub(super) struct Workspaces {
    pub manager: Option<Manager>,
    handles: Vec<(Handle, Workspace, bool)>,
}
impl Workspaces {
    pub fn activate(&self, id: u32) {
        if let Some(manager) = &self.manager
            && let Some((handle, _, _)) = self
                .handles
                .iter()
                .find(|(_, w, hidden)| w.id == id && w.can_activate && !hidden)
        {
            handle.activate();
            manager.commit();
        }
    }
}
impl Dispatch<Manager, ()> for Host {
    wayland_client::event_created_child!(Host,Manager,[
        manager::EVT_WORKSPACE_GROUP_OPCODE=>(Group,()),
        manager::EVT_WORKSPACE_OPCODE=>(Handle,())
    ]);
    fn event(host: &mut Self, _: &Manager, event: manager::Event, _: &(), _: &Connection, _: &Q) {
        let Some(panel) = host.panel.as_mut() else {
            return;
        };
        let state = &mut host.workspaces;
        match event {
            manager::Event::Workspace { workspace } => {
                let id = workspace.id().protocol_id();
                state.handles.push((
                    workspace,
                    Workspace {
                        id,
                        name: format!("Workspace {}", state.handles.len() + 1),
                        active: false,
                        urgent: false,
                        can_activate: false,
                    },
                    false,
                ));
            }
            manager::Event::Done => {
                panel.spaces = state
                    .handles
                    .iter()
                    .filter(|(_, _, hidden)| !*hidden)
                    .map(|(_, w, _)| w.clone())
                    .collect();
                host.dirty = true;
            }
            manager::Event::Finished => {
                state.manager = None;
                state.handles.clear();
                panel.spaces.clear();
                host.dirty = true;
            }
            _ => {}
        }
    }
}
impl Dispatch<Group, ()> for Host {
    fn event(_: &mut Self, g: &Group, event: group::Event, _: &(), _: &Connection, _: &Q) {
        if matches!(event, group::Event::Removed) {
            g.destroy();
        }
    }
}
impl Dispatch<Handle, ()> for Host {
    fn event(host: &mut Self, h: &Handle, event: workspace::Event, _: &(), _: &Connection, _: &Q) {
        let handles = &mut host.workspaces.handles;
        let Some((_, space, hidden)) = handles.iter_mut().find(|(handle, _, _)| handle == h) else {
            return;
        };
        match event {
            workspace::Event::Name { name } => space.name = name,
            workspace::Event::State {
                state: WEnum::Value(bits),
            } => {
                space.active = bits.contains(workspace::State::Active);
                space.urgent = bits.contains(workspace::State::Urgent);
                *hidden = bits.contains(workspace::State::Hidden);
            }
            workspace::Event::Capabilities {
                capabilities: WEnum::Value(bits),
            } => space.can_activate = bits.contains(workspace::WorkspaceCapabilities::Activate),
            workspace::Event::Removed => {
                handles.retain(|(handle, _, _)| handle != h);
                h.destroy();
            }
            _ => {}
        }
    }
}
