//! The workspace icons: the same Phosphor shapes as Desktop, outlined, or filled for
//! what is chosen.

use leptos::prelude::*;

#[derive(Clone, Copy)]
pub enum IconName {
    Menu,
    PanelRightOpen,
    PanelRightClose,
    Close,
    Plus,
    Inbox,
    Calendar,
    Blocks,
    LayoutDashboard,
    Settings,
    Temporary,
    Mic,
    ArrowUp,
    Square,
    Delete,
    Search,
    ChevronDown,
    ChevronsUpDown,
    Copy,
    Play,
    Cpu,
    CircleCheck,
    MemoryStick,
    User,
    Palette,
    Bell,
    Eye,
    GitBranch,
    GitFork,
    GitPullRequest,
    RefreshCw,
    ChartPie,
    Settings2,
    Map,
    Bot,
    FileText,
    SquareTerminal,
    Check,
    TierVerified,
    TierCommunity,
    TierLocal,
    Filter,
    ChevronLeft,
    ChevronRight,
    TriangleAlert,
    ExternalLink,
    Archive,
    Pencil,
    Globe,
    ArrowLeft,
    ArrowRight,
    Ellipsis,
}

impl IconName {
    pub(crate) fn href(self) -> &'static str {
        match self {
            Self::Menu => "#dusk-icon-menu",
            Self::PanelRightOpen => "#dusk-icon-panel-right-open",
            Self::PanelRightClose => "#dusk-icon-panel-right-close",
            Self::Close => "#dusk-icon-close",
            Self::Plus => "#dusk-icon-plus",
            Self::Inbox => "#dusk-icon-inbox",
            Self::Calendar => "#dusk-icon-calendar",
            Self::Blocks => "#dusk-icon-blocks",
            Self::LayoutDashboard => "#dusk-icon-layout-dashboard",
            Self::Settings => "#dusk-icon-settings",
            Self::Temporary => "#dusk-icon-temporary",
            Self::Mic => "#dusk-icon-mic",
            Self::ArrowUp => "#dusk-icon-arrow-up",
            Self::Square => "#dusk-icon-square",
            Self::Delete => "#dusk-icon-delete",
            Self::Search => "#dusk-icon-search",
            Self::ChevronDown => "#dusk-icon-chevron-down",
            Self::ChevronsUpDown => "#dusk-icon-chevrons-up-down",
            Self::Copy => "#dusk-icon-copy",
            Self::Play => "#dusk-icon-play",
            Self::Cpu => "#dusk-icon-cpu",
            Self::CircleCheck => "#dusk-icon-circle-check",
            Self::MemoryStick => "#dusk-icon-memory-stick",
            Self::User => "#dusk-icon-user",
            Self::Palette => "#dusk-icon-palette",
            Self::Bell => "#dusk-icon-bell",
            Self::Eye => "#dusk-icon-eye",
            Self::GitBranch => "#dusk-icon-git-branch",
            Self::GitFork => "#dusk-icon-git-fork",
            Self::GitPullRequest => "#dusk-icon-git-pull-request",
            Self::RefreshCw => "#dusk-icon-refresh-cw",
            Self::ChartPie => "#dusk-icon-chart-pie",
            Self::Settings2 => "#dusk-icon-settings-2",
            Self::Map => "#dusk-icon-map",
            Self::Bot => "#dusk-icon-bot",
            Self::FileText => "#dusk-icon-file-text",
            Self::SquareTerminal => "#dusk-icon-square-terminal",
            Self::Check => "#dusk-icon-check",
            Self::TierVerified => "#dusk-icon-tier-verified",
            Self::TierCommunity => "#dusk-icon-tier-community",
            Self::TierLocal => "#dusk-icon-tier-local",
            Self::Filter => "#dusk-icon-filter",
            Self::ChevronLeft => "#dusk-icon-chevron-left",
            Self::ChevronRight => "#dusk-icon-chevron-right",
            Self::TriangleAlert => "#dusk-icon-triangle-alert",
            Self::ExternalLink => "#dusk-icon-external-link",
            Self::Archive => "#dusk-icon-archive",
            Self::Pencil => "#dusk-icon-pencil",
            Self::Globe => "#dusk-icon-globe",
            Self::ArrowLeft => "#dusk-icon-arrow-left",
            Self::ArrowRight => "#dusk-icon-arrow-right",
            Self::Ellipsis => "#dusk-icon-ellipsis",
        }
    }
}

#[component]
pub fn IconDefinitions() -> impl IntoView {
    view! { <div class="icon-definitions" aria-hidden="true" inner_html=include_str!("../../assets/icons.svg")></div> }
}

/// The icon `name`, filled while `filled` holds: a chosen place, tab or page.
#[component]
pub fn Icon(name: IconName, #[prop(optional, into)] filled: Signal<bool>) -> impl IntoView {
    let href = move || {
        if filled.get() {
            format!("{}-fill", name.href())
        } else {
            name.href().to_owned()
        }
    };
    view! {
        <svg class="glyph" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
            <use href=href />
        </svg>
    }
}
