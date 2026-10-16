//! Durable delivery receipts and reconciliation independent of provider details.
use super::{hash, now, proof_for, Profile, RemoteError};
use crate::{
    board::{self, Board, Card},
    domain::PhaseStatus,
};
use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Binding {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub imported: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Operation {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub retry_at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Receipts {
    #[serde(default)]
    pub bindings: BTreeMap<String, Binding>,
    #[serde(default)]
    pub operations: BTreeMap<String, Operation>,
    #[serde(default)]
    pub creation: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<Value>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}
impl Receipts {
    pub fn read(home: &Path) -> Result<Self> {
        match std::fs::read(home.join("visibility/jira-state.json")) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    pub fn save(&self, home: &Path) -> Result<()> {
        board::atomic_write(
            &home.join("visibility/jira-state.json"),
            &serde_json::to_vec_pretty(self)?,
        )
    }
    pub fn check_connection(&mut self, profile: &Profile) -> Result<()> {
        let connection = json!({"cloud_id":profile.cloud_id,"board_id":profile.board_id,"project_key":profile.project_key});
        if self
            .connection
            .as_ref()
            .is_some_and(|old| *old != connection)
        {
            bail!("Jira destination changed; reconcile prior remote bindings before syncing");
        }
        self.connection = Some(connection);
        Ok(())
    }
}
#[async_trait]
pub trait Adapter: Send {
    /// Resolve each effort against the original connection, never a prior effort's overrides.
    fn configure(&mut self, _effort: &str) -> Result<()> {
        Ok(())
    }
    async fn ensure(
        &mut self,
        identity: &str,
        title: &str,
        description: &str,
        parent: Option<&Binding>,
        allow_create: bool,
    ) -> Result<Binding>;
    async fn progress(
        &mut self,
        binding: &Binding,
        state: &str,
        message: &str,
        marker: &str,
    ) -> Result<String>;
}
async fn ensure<A: Adapter>(
    home: &Path,
    receipts: &mut Receipts,
    adapter: &mut A,
    identity: &str,
    title: &str,
    description: &str,
    parent: Option<&Binding>,
) -> Result<Binding> {
    if let Some(binding) = receipts.bindings.get(identity) {
        return Ok(binding.clone());
    }
    let uncertain = receipts.creation.contains_key(identity);
    receipts
        .creation
        .insert(identity.into(), json!({"status":"inflight"}));
    receipts.save(home)?;
    match adapter
        .ensure(identity, title, description, parent, !uncertain)
        .await
    {
        Ok(binding) => {
            if binding.key.trim().is_empty()
                || receipts.bindings.values().any(|old| old.key == binding.key)
            {
                return Err(RemoteError::new(
                    "publication returned an empty or already-bound issue; reconcile before retry",
                    true,
                )
                .into());
            }
            receipts.bindings.insert(identity.into(), binding.clone());
            receipts.creation.remove(identity);
            receipts.save(home)?;
            Ok(binding)
        }
        Err(e) => {
            if !e.downcast_ref::<RemoteError>().is_some_and(|e| e.ambiguous) {
                receipts.creation.remove(identity);
            }
            receipts.save(home)?;
            Err(e)
        }
    }
}
struct Event<'a> {
    id: String,
    binding: &'a Binding,
    state: &'a str,
    text: String,
    card: Option<String>,
    effort: Option<String>,
}
async fn deliver<A: Adapter>(
    home: &Path,
    receipts: &mut Receipts,
    adapter: &mut A,
    event: Event<'_>,
) -> Result<()> {
    let old = receipts
        .operations
        .get(&event.id)
        .cloned()
        .unwrap_or_default();
    if matches!(old.status.as_str(), "delivered" | "review") || old.retry_at > now() as f64 {
        return Ok(());
    }
    let mut operation = Operation {
        card: event.card,
        effort: event.effort,
        state: Some(event.state.into()),
        ..Default::default()
    };
    match adapter
        .progress(
            event.binding,
            event.state,
            &event.text,
            &format!("koi-event-{}", event.id),
        )
        .await
    {
        Ok(status) => operation.status = status,
        Err(e) => {
            operation.status = "pending".into();
            operation.attempts = old.attempts.saturating_add(1);
            operation.retry_at = (now() + 2u64.pow(operation.attempts.min(8)).min(300)) as f64;
            operation.error = Some(e.to_string());
        }
    }
    receipts.operations.insert(event.id, operation);
    receipts.save(home)
}
pub async fn sync<A: Adapter>(
    home: &Path,
    adapter: &mut A,
    profile: &Profile,
    b: &Board,
) -> Result<Receipts> {
    let mut receipts = Receipts::read(home)?;
    receipts.check_connection(profile)?;
    for effort in &b.efforts {
        if (effort.cards.is_empty()
            && effort
                .extra
                .get("retired_cards")
                .and_then(Value::as_array)
                .is_none_or(|r| r.is_empty()))
            || !profile.efforts.contains(&effort.id)
        {
            continue;
        }
        adapter.configure(&effort.id)?;
        let effective = profile.for_effort(&effort.id)?;
        let parent_id = format!("{}:{}", b.project_id, effort.id);
        let parent = ensure(
            home,
            &mut receipts,
            adapter,
            &parent_id,
            &effort.title,
            &format!("Engineering effort {}", effort.id),
            None,
        )
        .await?;
        for card in &effort.cards {
            let identity = format!("{}:{}", b.project_id, card.id);
            let binding = ensure(
                home,
                &mut receipts,
                adapter,
                &identity,
                &card.title,
                &card.description,
                Some(&parent),
            )
            .await?;
            let state = card.state();
            let proof = proof_for(home, &b.project_id, card)?;
            if state == "done" && proof.is_none() {
                continue;
            }
            let event = json!({"mapping":effective.states,"stage":card.status,"commit":proof.as_ref().map(|p|&p.commit),"blocked":card.blocked});
            let id = hash(format!("{identity}:{}", serde_json::to_string(&event)?));
            let mut text = format!("{} — {}: {state}.", card.phase_id, card.title);
            if let Some(proof) = proof {
                text.push_str(&format!("\nVerification passed. Commit: {}", proof.commit));
            }
            if let Some(reason) = &card.blocked {
                text.push_str(&format!("\n{reason}"));
            }
            deliver(
                home,
                &mut receipts,
                adapter,
                Event {
                    id,
                    binding: &binding,
                    state,
                    text,
                    card: Some(card.id.clone()),
                    effort: None,
                },
            )
            .await?;
        }
        if let Some(retired) = effort.extra.get("retired_cards") {
            #[derive(Deserialize)]
            struct Retirement {
                card: Card,
                reason: String,
            }
            for removal in serde_json::from_value::<Vec<Retirement>>(retired.clone())? {
                let identity = format!("{}:{}", b.project_id, removal.card.id);
                if let Some(binding) = receipts.bindings.get(&identity).cloned() {
                    let id = format!("removed-{}", hash(format!("{identity}{}", removal.reason)));
                    deliver(
                        home,
                        &mut receipts,
                        adapter,
                        Event {
                            id,
                            binding: &binding,
                            state: "withdrawn",
                            text: format!("Removed from local execution: {}", removal.reason),
                            card: Some(removal.card.id),
                            effort: None,
                        },
                    )
                    .await?;
                }
            }
        }
        match std::fs::read_to_string(home.join("visibility/halts.jsonl")) {
            Ok(text) => {
                for line in text.lines().filter(|s| !s.trim().is_empty()) {
                    let incident: Value = serde_json::from_str(line)?;
                    if incident["effort"].as_str() != Some(&effort.id) {
                        continue;
                    }
                    let identity = format!(
                        "{}:{}",
                        b.project_id,
                        incident["card"].as_str().unwrap_or("")
                    );
                    let binding = receipts.bindings.get(&identity).unwrap_or(&parent).clone();
                    let id = format!("halt-{}", hash(serde_json::to_vec(&incident)?));
                    deliver(
                        home,
                        &mut receipts,
                        adapter,
                        Event {
                            id,
                            binding: &binding,
                            state: "halted",
                            text: format!(
                                "Execution halted: {}",
                                incident["reason"].as_str().context("halt reason")?
                            ),
                            card: None,
                            effort: Some(effort.id.clone()),
                        },
                    )
                    .await?;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let mut complete = !effort.cards.is_empty();
        for card in &effort.cards {
            complete &=
                card.status == PhaseStatus::Done && proof_for(home, &b.project_id, card)?.is_some();
        }
        let state = if complete {
            "done"
        } else if effort.cards.iter().any(|c| c.status != PhaseStatus::Todo) {
            "active"
        } else {
            "todo"
        };
        let event = json!({"state":state,"count":effort.cards.len(),"mapping":effective.parent_states.as_ref().unwrap_or(&effective.states)});
        let id = hash(format!(
            "{parent_id}:parent:{}",
            serde_json::to_string(&event)?
        ));
        deliver(
            home,
            &mut receipts,
            adapter,
            Event {
                id,
                binding: &parent,
                state,
                text: format!(
                    "Effort {}: {state}; {} cards.",
                    effort.title,
                    effort.cards.len()
                ),
                card: None,
                effort: Some(effort.id.clone()),
            },
        )
        .await?;
    }
    Ok(receipts)
}
