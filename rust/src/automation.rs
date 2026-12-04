use crate::connectivity::{AdbClient, AdbError};
use crate::control::{AndroidController, AndroidKey};
use crate::core::DeviceLockManager;
use crate::ui::UiInspector;
use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct Workflow {
    pub name: String,
    pub steps: Vec<WorkflowStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum WorkflowStep {
    PressKey(AndroidKey),
    ClickText(String),
    WaitForText {
        text: String,
        timeout_ms: u64,
        poll_interval_ms: u64,
    },
    LaunchApp(String),
    StopApp(String),
    Delay {
        duration_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepResult {
    pub index: usize,
    pub action: String,
    pub elapsed_ms: u128,
}

#[derive(Debug, Clone)]
pub struct AutomationEngine {
    controller: AndroidController,
    inspector: UiInspector,
    cancelled: Arc<AtomicBool>,
}

impl Default for AutomationEngine {
    fn default() -> Self {
        Self::new(AdbClient::default())
    }
}

impl AutomationEngine {
    pub fn new(adb: AdbClient) -> Self {
        Self::new_with_locks(adb, DeviceLockManager::default())
    }

    pub fn new_with_locks(adb: AdbClient, locks: DeviceLockManager) -> Self {
        Self {
            controller: AndroidController::new_with_locks(adb.clone(), locks.clone()),
            inspector: UiInspector::new_with_locks(adb, locks),
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel_handle(&self) -> Arc<AtomicBool> {
        self.cancelled.clone()
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
    pub fn reset_cancellation(&self) {
        self.cancelled.store(false, Ordering::SeqCst);
    }

    /// Executes steps sequentially. UI waits are bounded and polling is cancellation-aware.
    /// Actions are not automatically retried: replaying a tap or app launch may not be idempotent.
    pub fn execute(&self, serial: &str, workflow: &Workflow) -> Result<Vec<StepResult>, AdbError> {
        validate_workflow(workflow)?;
        let mut results = Vec::with_capacity(workflow.steps.len());
        for (index, step) in workflow.steps.iter().enumerate() {
            self.check_cancelled()?;
            let started = Instant::now();
            let step_budget = match step {
                WorkflowStep::WaitForText { timeout_ms, .. } => timeout_ms.saturating_add(30_000),
                WorkflowStep::Delay { duration_ms } => duration_ms.saturating_add(30_000),
                _ => 30_000,
            };
            let action_deadline = started + Duration::from_millis(step_budget);
            let action = match step {
                WorkflowStep::PressKey(key) => {
                    self.controller.press_key(serial, *key)?;
                    format!("press_key:{key}")
                }
                WorkflowStep::ClickText(text) => {
                    self.inspector.click_unique_by_text(serial, text)?;
                    "click_text".into()
                }
                WorkflowStep::WaitForText {
                    text,
                    timeout_ms,
                    poll_interval_ms,
                } => {
                    if text.is_empty()
                        || *timeout_ms == 0
                        || *timeout_ms > 300_000
                        || *poll_interval_ms == 0
                        || *poll_interval_ms > 10_000
                    {
                        return Err(AdbError("invalid WaitForText: text must be non-empty, timeout 1..300000ms, poll interval 1..10000ms".into()));
                    }
                    let deadline = Instant::now() + Duration::from_millis(*timeout_ms);
                    loop {
                        self.check_cancelled()?;
                        if Instant::now() >= deadline {
                            return Err(AdbError(format!("timed out waiting for UI text: {text}")));
                        }
                        let snapshot = self.inspector.dump_hierarchy(serial)?;
                        if snapshot.find_by_text(text).iter().any(|e| e.enabled) {
                            break;
                        }
                        if Instant::now() >= deadline {
                            return Err(AdbError(format!("timed out waiting for UI text: {text}")));
                        }
                        self.sleep_cancellable(Duration::from_millis(
                            (*poll_interval_ms)
                                .min(
                                    deadline
                                        .saturating_duration_since(Instant::now())
                                        .as_millis() as u64,
                                )
                                .max(1),
                        ))?;
                    }
                    "wait_for_text".into()
                }
                WorkflowStep::LaunchApp(package) => {
                    self.controller.launch_app(serial, package)?;
                    "launch_app".into()
                }
                WorkflowStep::StopApp(package) => {
                    self.controller.stop_app(serial, package)?;
                    "stop_app".into()
                }
                WorkflowStep::Delay { duration_ms } => {
                    if *duration_ms > 300_000 {
                        return Err(AdbError("workflow delay cannot exceed 300000 ms".into()));
                    }
                    self.sleep_cancellable(Duration::from_millis(*duration_ms))?;
                    "delay".into()
                }
            };
            if Instant::now() > action_deadline {
                return Err(AdbError(format!(
                    "workflow step {index} exceeded 30000 ms execution deadline"
                )));
            }
            results.push(StepResult {
                index,
                action,
                elapsed_ms: started.elapsed().as_millis(),
            });
        }
        Ok(results)
    }

    fn check_cancelled(&self) -> Result<(), AdbError> {
        if self.cancelled.load(Ordering::SeqCst) {
            Err(AdbError("workflow cancelled".into()))
        } else {
            Ok(())
        }
    }

    fn sleep_cancellable(&self, duration: Duration) -> Result<(), AdbError> {
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            self.check_cancelled()?;
            thread::sleep(
                deadline
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(25)),
            );
        }
        self.check_cancelled()
    }
}

pub fn validate_workflow(workflow: &Workflow) -> Result<(), AdbError> {
    if workflow.name.trim().is_empty() || workflow.name.chars().count() > 128 {
        return Err(AdbError(
            "workflow name must contain 1 to 128 non-whitespace characters".into(),
        ));
    }
    if workflow.steps.is_empty() || workflow.steps.len() > 50 {
        return Err(AdbError(
            "workflow must contain between 1 and 50 steps".into(),
        ));
    }
    for (index, step) in workflow.steps.iter().enumerate() {
        let invalid = match step {
            WorkflowStep::ClickText(text) => text.is_empty() || text.chars().count() > 512,
            WorkflowStep::WaitForText {
                text,
                timeout_ms,
                poll_interval_ms,
            } => {
                text.is_empty()
                    || text.chars().count() > 512
                    || *timeout_ms == 0
                    || *timeout_ms > 300_000
                    || *poll_interval_ms == 0
                    || *poll_interval_ms > 10_000
            }
            WorkflowStep::LaunchApp(package) | WorkflowStep::StopApp(package) => {
                package.len() > 255 || !crate::control::is_valid_package(package)
            }
            WorkflowStep::Delay { duration_ms } => *duration_ms > 300_000,
            WorkflowStep::PressKey(_) => false,
        };
        if invalid {
            return Err(AdbError(format!(
                "workflow step {index} has invalid parameters"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_workflow_name_without_device_io() {
        let engine = AutomationEngine::default();
        let workflow = Workflow {
            name: "  ".into(),
            steps: vec![],
        };
        assert!(
            engine
                .execute("no-device", &workflow)
                .unwrap_err()
                .0
                .contains("workflow name")
        );
    }

    #[test]
    fn cancellation_is_observed_before_first_step() {
        let engine = AutomationEngine::default();
        engine.cancel();
        let workflow = Workflow {
            name: "cancel-test".into(),
            steps: vec![WorkflowStep::Delay { duration_ms: 1 }],
        };
        assert!(
            engine
                .execute("no-device", &workflow)
                .unwrap_err()
                .0
                .contains("cancelled")
        );
    }

    #[test]
    fn cancellation_is_observed_during_delay() {
        let engine = AutomationEngine::default();
        let worker = engine.clone();
        let handle = std::thread::spawn(move || {
            worker.execute(
                "no-device",
                &Workflow {
                    name: "mid-cancel".into(),
                    steps: vec![WorkflowStep::Delay { duration_ms: 2_000 }],
                },
            )
        });
        std::thread::sleep(Duration::from_millis(75));
        engine.cancel();
        let error = handle.join().unwrap().unwrap_err();
        assert!(error.0.contains("cancelled"));
    }

    #[test]
    fn workflow_validation_rejects_invalid_later_step_before_execution() {
        let workflow = Workflow {
            name: "preflight".into(),
            steps: vec![
                WorkflowStep::PressKey(AndroidKey::Home),
                WorkflowStep::LaunchApp("bad;package".into()),
            ],
        };
        assert!(validate_workflow(&workflow).is_err());
    }

    #[test]
    fn workflow_validation_enforces_step_count() {
        let workflow = Workflow {
            name: "too-many".into(),
            steps: vec![WorkflowStep::Delay { duration_ms: 0 }; 51],
        };
        assert!(validate_workflow(&workflow).is_err());
    }

    #[test]
    fn delay_limit_is_validated_before_sleep() {
        let engine = AutomationEngine::default();
        let workflow = Workflow {
            name: "limit-test".into(),
            steps: vec![WorkflowStep::Delay {
                duration_ms: 300_001,
            }],
        };
        assert!(
            engine
                .execute("no-device", &workflow)
                .unwrap_err()
                .0
                .contains("invalid parameters")
        );
    }
}
