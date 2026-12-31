use std::collections::HashMap;

use crate::ids::{GroupId, ProfileId, TabId, WindowId};

pub const MAX_LOST_OPENERS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    Tab(TabId),
    Group(GroupId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LostOpener {
    pub opened: Opened,
    pub opener: TabId,
    pub window: WindowId,
    pub profile: ProfileId,
    pub follows: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LostOpeners(Vec<LostOpener>);

impl LostOpeners {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn keep(&mut self, lost: LostOpener) {
        if let Some(at) = self.0.iter().position(|l| l.opened == lost.opened) {
            if !lost.follows {
                return;
            }
            self.0.remove(at);
        }
        self.0.push(lost);
        let over = self.0.len().saturating_sub(MAX_LOST_OPENERS);
        self.0.drain(..over);
    }

    pub fn follow_no_more(&mut self, window: &WindowId, profile: &ProfileId) {
        for lost in &mut self.0 {
            if matches!(lost.opened, Opened::Tab(_))
                && lost.window == *window
                && lost.profile == *profile
            {
                lost.follows = false;
            }
        }
    }

    pub fn rename(
        &mut self,
        window: &WindowId,
        tabs: &HashMap<TabId, TabId>,
        groups: &HashMap<GroupId, GroupId>,
    ) {
        for lost in &mut self.0 {
            let opened = match &lost.opened {
                Opened::Tab(id) => tabs.get(id).cloned().map(Opened::Tab),
                Opened::Group(id) => groups.get(id).cloned().map(Opened::Group),
            };
            let opener = tabs.get(&lost.opener).cloned();
            if opened.is_some() || opener.is_some() {
                lost.window = window.clone();
            }
            lost.opened = opened.unwrap_or_else(|| lost.opened.clone());
            lost.opener = opener.unwrap_or_else(|| lost.opener.clone());
        }
    }

    pub fn take_open(&mut self, open: impl Fn(&LostOpener) -> bool) -> Vec<LostOpener> {
        self.0.extract_if(.., |lost| open(lost)).collect()
    }
}
