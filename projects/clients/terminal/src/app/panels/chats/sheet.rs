//! Small windows of the chats work: a skill change's diff, the shell block to run when
//! an answer has several, what an update brought, and the first run's welcome.

use dusk_protocol::{
    catalog::{SkillChange, SkillDiff},
    config::ApprovalPolicy,
};

pub enum Sheet {
    /// A skill change and its diff once read; `u` undoes the change.
    SkillDiff {
        change: SkillChange,
        diff: Option<SkillDiff>,
        error: Option<String>,
        /// The line kept in view while scrolling.
        row: usize,
    },
    /// An answer's shell blocks, to choose the one to run.
    RunPick {
        blocks: Vec<String>,
        selected: usize,
        /// The screen rows each block took on the last frame, for the mouse.
        hits: Vec<(u16, usize)>,
    },
    /// What came since `from`, the version that ran last; shown once after an update.
    WhatsNew {
        from: Option<String>,
        row: usize,
    },
    Welcome(Welcome),
}

/// The first run's pages, as the desktop's welcome in terminal form.
pub struct Welcome {
    pub page: Page,
    /// The approval mode under the cursor on the Access page.
    pub selected: usize,
    /// Sandbox needs a plugin that confines commands.
    pub sandbox: bool,
    /// The default approval mode for new chats as it stands.
    pub chosen: ApprovalPolicy,
    /// The model new chats use, once one is connected.
    pub model: Option<String>,
    /// The screen rows each mode took on the last frame, for the mouse.
    pub hits: Vec<(u16, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Model,
    Access,
    Ready,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Model, Page::Access, Page::Ready];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|page| *page == self).unwrap_or(0)
    }

    /// The page `step` places away, if there is one.
    pub fn turned(self, step: isize) -> Option<Page> {
        let index = self.index().checked_add_signed(step)?;
        Self::ALL.get(index).copied()
    }
}

impl Welcome {
    pub fn new(page: Page, sandbox: bool, chosen: ApprovalPolicy, model: Option<String>) -> Self {
        let selected = ApprovalPolicy::ALL
            .iter()
            .position(|policy| *policy == chosen)
            .unwrap_or(0);
        Self {
            page,
            selected,
            sandbox,
            chosen,
            model,
            hits: Vec::new(),
        }
    }

    /// Whether a mode can be picked here: Sandbox only while a plugin confines commands.
    pub fn usable(&self, policy: ApprovalPolicy) -> bool {
        policy != ApprovalPolicy::Sandbox || self.sandbox
    }
}
