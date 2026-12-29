//! One scenario of `fixtures/`, cut at the calls that the first viewer made, so a test can
//! replay what the gateway sent between them.

#![allow(dead_code)]

use serde_json::Value;

pub struct Call {
    pub method: String,
    pub params: Value,
}

pub enum Step {
    Call(Call),
    Event(Value),
}

pub struct Recording {
    pub steps: Vec<Step>,
    /// The session that the scenario runs in.
    pub session: String,
    /// The rows of the last transcript that was read.
    pub rows: Value,
    /// What the gateway answered, by the method that was called, in order.
    answers: Vec<(String, Value)>,
    ids: Vec<(String, String)>,
}

impl Recording {
    /// The scenario as viewer `a` saw it.
    pub fn of(version: &str, name: &str) -> Self {
        Self::seen_by(version, name, "a")
    }

    pub fn seen_by(version: &str, name: &str, viewer: &str) -> Self {
        let path = format!(
            "{}/../fixtures/{version}/{name}.jsonl",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).expect("a recorded scenario");
        let mut steps = Vec::new();
        let mut session = String::new();
        let mut rows = Value::Null;
        let mut answers = Vec::new();
        let mut asked: Vec<(Value, String)> = Vec::new();
        for line in text.lines() {
            let mut line: Value = serde_json::from_str(line).expect("a recorded line");
            if line["viewer"] != viewer {
                continue;
            }
            let sent = line["dir"] == "send";
            let frame = line["frame"].take();
            match frame["method"].as_str() {
                Some("event") => steps.push(Step::Event(frame)),
                Some(method) if sent => {
                    if let Some(id) = frame["params"]["session_id"].as_str()
                        && session.is_empty()
                    {
                        session = id.to_string();
                    }
                    asked.push((frame["id"].clone(), method.to_string()));
                    steps.push(Step::Call(Call {
                        method: method.to_string(),
                        params: frame["params"].clone(),
                    }));
                }
                _ => {
                    if frame["result"]["rows"]
                        .as_array()
                        .is_some_and(|r| !r.is_empty())
                    {
                        rows = frame["result"]["rows"].clone();
                    }
                    if let Some((_, method)) = asked.iter().find(|(id, _)| *id == frame["id"]) {
                        answers.push((method.clone(), frame["result"].clone()));
                    }
                }
            }
        }
        Self {
            steps,
            session,
            rows,
            answers,
            ids: Vec::new(),
        }
    }

    /// The answers to the calls of a method, in order.
    pub fn answers(&self, method: &str) -> Vec<&Value> {
        let of = self.answers.iter().filter(|(name, _)| name == method);
        of.map(|(_, result)| result).collect()
    }

    /// The parameters of the calls of a method, in order.
    pub fn calls(&self, method: &str) -> Vec<&Value> {
        self.steps
            .iter()
            .filter_map(|step| match step {
                Step::Call(call) if call.method == method => Some(&call.params),
                _ => None,
            })
            .collect()
    }

    /// From now on, an id that the recording has reads as the one that the core sent.
    pub fn rename(&mut self, recorded: &str, sent: &str) {
        self.ids.push((recorded.to_string(), sent.to_string()));
    }

    pub fn renamed(&self, value: &Value) -> Value {
        let mut text = value.to_string();
        for (recorded, sent) in &self.ids {
            text = text.replace(recorded.as_str(), sent);
        }
        serde_json::from_str(&text).expect("the same value")
    }

    /// Where the `nth` call of a method is among the steps.
    pub fn at(&self, method: &str, nth: usize) -> usize {
        self.steps
            .iter()
            .enumerate()
            .filter(|(_, step)| matches!(step, Step::Call(call) if call.method == method))
            .nth(nth)
            .map(|(index, _)| index)
            .unwrap_or_else(|| panic!("no call {nth} of {method}"))
    }

    /// Where the `nth` event of a kind is among the steps.
    pub fn event_at(&self, kind: &str, nth: usize) -> usize {
        self.steps
            .iter()
            .enumerate()
            .filter(
                |(_, step)| matches!(step, Step::Event(frame) if frame["params"]["type"] == kind),
            )
            .nth(nth)
            .map(|(index, _)| index)
            .unwrap_or_else(|| panic!("no event {nth} of {kind}"))
    }

    /// The events among some steps, as the core would get them.
    pub fn events(&self, steps: std::ops::Range<usize>) -> Vec<Value> {
        self.steps[steps]
            .iter()
            .filter_map(|step| match step {
                Step::Event(frame) => Some(self.renamed(frame)),
                Step::Call(_) => None,
            })
            .collect()
    }

    pub fn end(&self) -> usize {
        self.steps.len()
    }
}
