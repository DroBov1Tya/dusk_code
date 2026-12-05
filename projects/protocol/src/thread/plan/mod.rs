//! What a thread works toward: its task board and the plan a team runs, and the standing
//! goal with the check that ends a task.

mod goal;
mod task;

pub use goal::{Goal, GoalCheck, GoalEvaluation, GoalStatus, GoalVerdict, MAX_GOAL_CHARS};
pub use task::{
    PLAN_PAGE_DONE, PlanCounts, PlanPage, Task, TaskBranch, TaskDuty, TaskItem, TaskMerge,
    TaskOwner, TaskStatus, WaitsOn, current_task,
};
