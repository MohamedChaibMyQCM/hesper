//! Apps that paired devices may start. The engine keeps the list.

use hesper_engine::{Answer, App, Command};
use serde_json::{json, Value};

/// The engine answers about apps with this in place of a device.
pub const ANSWER: &str = "app";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    Allow { name: String, path: String },
    Remove { name: String },
}

#[derive(Default)]
pub struct Apps {
    /// Nothing until the engine tells: an older one never does.
    list: Option<Vec<App>>,
    to_send: Option<Command>,
    asked: Option<Wish>,
    problem: Option<&'static str>,
}

impl Apps {
    pub fn set(&mut self, list: Vec<App>) {
        self.list = Some(list);
    }

    pub fn ask(&mut self, wish: Wish) -> Result<(), String> {
        let list = self.list.as_ref().ok_or("The engine is not connected.")?;
        if self.asked.is_some() {
            return Err("Hesper is still busy with the last app. Try again in a moment.".into());
        }
        self.to_send = Some(match &wish {
            Wish::Allow { name, path } => Command::AllowApp {
                name: name.clone(),
                path: path.clone(),
            },
            Wish::Remove { name } => {
                let app = list
                    .iter()
                    .find(|a| a.name == *name)
                    .ok_or("That app is already removed.")?;
                if app.desktop {
                    return Err(
                        "Devices need the desktop to use this PC. To keep a device out, remove the device.".into(),
                    );
                }
                Command::RemoveApp { name: name.clone() }
            }
        });
        self.asked = Some(wish);
        self.problem = None;
        Ok(())
    }

    pub fn next_command(&mut self) -> Option<Command> {
        self.to_send.take()
    }

    /// Gives back what was done, to write it down.
    pub fn on_answer(&mut self, answer: &Answer) -> Option<Wish> {
        let asked = self.asked.take()?;
        if answer.ok {
            return Some(asked);
        }
        self.problem = Some(match answer.why.as_str() {
            "exists" => "An app with that name is already in the list.",
            "full" => "The list is full. Remove an app first.",
            "gone" => "That app is already removed.",
            "not-allowed" => "Only an administrator of this PC can change this.",
            "not-saved" => "The engine could not save its list of apps.",
            _ => "The engine does not accept that app.",
        });
        None
    }

    /// For Hesper's page.
    pub fn view(&self) -> Value {
        json!({ "list": self.list, "busy": self.asked.is_some(), "problem": self.problem })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(ok: bool, why: &str) -> Answer {
        Answer {
            id: ANSWER.into(),
            ok,
            why: why.into(),
        }
    }

    #[test]
    fn one_change_at_a_time_and_the_desktop_stays() {
        let mut apps = Apps::default();
        let paint = Wish::Allow {
            name: "Paint".into(),
            path: r"C:\Paint.exe".into(),
        };
        assert!(apps.ask(paint.clone()).is_err(), "no engine");
        let app = |name: &str, desktop| App {
            name: name.into(),
            desktop,
        };
        apps.set(vec![app("Desktop", true), app("Game", false)]);
        let remove = |name: &str| Wish::Remove { name: name.into() };
        assert!(apps.ask(remove("Desktop")).unwrap_err().contains("need the desktop"));
        assert!(apps.ask(remove("Other")).is_err());
        apps.ask(paint.clone()).unwrap();
        assert!(apps.ask(remove("Game")).unwrap_err().contains("busy"));
        assert!(matches!(apps.next_command(), Some(Command::AllowApp { .. })));
        assert_eq!(apps.next_command(), None);
        assert_eq!(apps.on_answer(&answer(true, "")), Some(paint.clone()));
        apps.ask(paint).unwrap();
        assert_eq!(apps.on_answer(&answer(false, "exists")), None);
        assert!(apps.view()["problem"].as_str().unwrap().contains("already"));
        assert_eq!(apps.on_answer(&answer(true, "")), None, "nothing was asked");
    }
}
