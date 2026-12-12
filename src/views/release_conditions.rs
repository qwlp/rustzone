use crate::{
    RustZone,
    lecturer::Kind,
    lecturer_manage::{ManageData, plain},
    ui::{button, button_icon, caption},
};
use anyhow::{Context, Result, ensure};
use rune::{El, TextEdit, col, row};
use serde_json::{Value, json};

#[derive(Default)]
pub struct Conditions {
    pub data: Option<Value>,
    pub topic: TextEdit,
    pub remove: Option<usize>,
}
fn target(kind: Kind) -> &'static str {
    match kind {
        Kind::Quiz => "quizzes",
        Kind::Assignment => "dropboxes",
        Kind::Module | Kind::Lesson => "contentObjects",
        Kind::Announcement => "news",
    }
}
fn change(data: &mut Value, remove: Option<usize>, topic: &str) -> Result<()> {
    let params = &mut data["Expression"]["ExpressionParams"];
    ensure!(
        matches!(params["Operator"].as_str(), Some("All" | "Any")),
        "Unsupported release rule"
    );
    let operands = params["Operands"]
        .as_array_mut()
        .context("Missing release conditions")?;
    if let Some(index) = remove {
        ensure!(index < operands.len(), "Unknown condition");
        operands.remove(index);
    } else {
        let id = topic
            .trim()
            .parse::<u64>()
            .context("Enter the required topic ID.")?;
        ensure!(
            id > 0
                && !operands
                    .iter()
                    .any(|c| c["CompletesContentTopicParams"]["TopicId"] == id),
            "Choose a different topic."
        );
        operands.push(json!({"Type":"CompletesContentTopic","State":null,"CompletesContentTopicParams":{"TopicId":id}}));
    }
    Ok(())
}
impl RustZone {
    fn conditions_action(&mut self, write: bool) {
        let m = &self.lecturer.manage;
        let Some(item) = &m.selected else { return };
        let suffix = format!("{}/{}", target(item.kind), item.id);
        let previous = m.conditions.data.clone();
        let remove = m.conditions.remove;
        let topic = m.conditions.topic.text.clone();
        self.run_lecturer_management(write, move |client, course| {
            let path = format!(
                "/d2l/api/lp/{}/{course}/conditionalRelease/conditions/{suffix}",
                client.lp
            );
            let mut data: Value = client.json(&path)?;
            if write {
                ensure!(
                    previous.as_ref() == Some(&data),
                    "Release conditions changed. Reload before saving."
                );
                change(&mut data, remove, &topic)?;
                client.author_json(course, "PUT", &path, data.clone())?;
                data = client
                    .json(&path)
                    .context("Saved. Reload to see the updated conditions.")?;
            }
            Ok(ManageData::Conditions(data))
        });
    }
    pub fn conditions_view(&self) -> El {
        let state = &self.lecturer.manage.conditions;
        let mut view = col().w_full().gap(10.);
        let Some(data) = &state.data else {
            return view.child(
                row().child(
                    button_icon("conditions/open", "lock", "Release conditions")
                        .on_press(|s: &mut RustZone| s.conditions_action(false)),
                ),
            );
        };
        let params = &data["Expression"]["ExpressionParams"];
        let mode = params["Operator"].as_str().unwrap_or("Unknown");
        view = view.child(
            row()
                .items_center()
                .gap(12.)
                .child(caption(format!("Release conditions · {mode}")))
                .child(
                    crate::ui::icon_button("conditions/reload", "refresh", "Reload conditions")
                        .on_press(|s: &mut RustZone| s.conditions_action(false)),
                ),
        );
        for (i, c) in params["Operands"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let mut label = plain(&c["Text"]);
            if label.is_empty() {
                label = c["Type"].as_str().unwrap_or("Condition").into()
            }
            let asking = state.remove == Some(i);
            let mut line = row()
                .items_center()
                .gap(8.)
                .child(caption(label).wrap().grow(1.).min_w(0.))
                .child(
                    button(
                        format!("conditions/remove/{i}"),
                        if asking { "Confirm removal" } else { "Remove" },
                    )
                    .on_press(move |s: &mut RustZone| {
                        if asking {
                            s.conditions_action(true)
                        } else {
                            s.lecturer.manage.conditions.remove = Some(i)
                        }
                    }),
                );
            if asking {
                line = line.child(
                    button("conditions/cancel", "Cancel")
                        .on_press(|s: &mut RustZone| s.lecturer.manage.conditions.remove = None),
                )
            }
            view = view.child(line);
        }
        if state.remove.is_none() {
            view = view
                .child(crate::views::lecturer::input_field(
                    "conditions/topic",
                    "Completed topic",
                    &state.topic,
                    "Topic ID",
                    false,
                    |s| &mut s.lecturer.manage.conditions.topic,
                ))
                .child(
                    row().child(
                        button_icon("conditions/add", "plus", "Add condition")
                            .on_press(|s: &mut RustZone| s.conditions_action(true)),
                    ),
                );
        }
        view
    }
}
#[test]
fn preserves_existing_state() {
    let mut data = json!({"Expression":{"ExpressionParams":{"Operator":"All","Operands":[{"Type":"Future","State":"old"}]}}});
    let old = data.clone();
    change(&mut data, None, "23").unwrap();
    change(&mut data, Some(1), "").unwrap();
    assert_eq!(data, old);
}
