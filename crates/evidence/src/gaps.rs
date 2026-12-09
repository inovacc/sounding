//! Mandate-to-Jira-to-repository analysis (directive §6), deterministic: it reads the relations and the records'
//! `related_entities` and says what is missing, with the records behind each finding, and proposes subtasks. It
//! never writes to Jira; a proposal is text for a person to take or leave.
//!
//! Node kinds it reads: `requirement` (a requirement of a mandate), `jira_issue`, `repository`, `evidence`.
//! A requirement is covered when an issue `implements` or `documents` it; an issue has business evidence when a
//! record names it in `related_entities` or a relation resting on records touches it; an issue is placed when a
//! repository `implements` it or it `affects` one.

use std::collections::{BTreeMap, BTreeSet};

use crate::{EvidenceError, Node, Origin, Relation, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GapKind {
    /// A requirement no issue implements or documents.
    RequirementWithoutIssue,
    /// An issue nothing in the records supports: only inferred relations, or none.
    IssueWithoutEvidence,
    /// An issue no repository is related to: the implementation has no known place.
    IssueWithoutRepository,
    /// Two things the records say disagree.
    Contradiction,
}

impl GapKind {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            GapKind::RequirementWithoutIssue => "requisito sin historia",
            GapKind::IssueWithoutEvidence => "historia sin evidencia de negocio",
            GapKind::IssueWithoutRepository => "historia sin repositorio",
            GapKind::Contradiction => "contradicción",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub kind: GapKind,
    pub subject: Node,
    pub detail: String,
    /// The records the finding rests on.
    pub evidence: Vec<String>,
}

/// A subtask proposed for a person to create (directive §6); never created by Sounding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    /// `investigation`, `implementation`, `testing`, `defect` or `blocker`.
    pub kind: &'static str,
    pub parent: Option<Node>,
    pub objective: String,
    pub rationale: String,
    pub affected: Vec<Node>,
    pub evidence: Vec<String>,
    pub questions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub requirements: usize,
    pub issues: usize,
    pub gaps: Vec<Gap>,
    pub proposals: Vec<Proposal>,
}

/// The analysis over everything in `store`.
///
/// # Errors
/// When the store cannot be read.
pub fn analyze(store: &Store) -> Result<Report, EvidenceError> {
    let rels = store.all_relations()?;
    let named = store.related_entities()?;
    let mut requirements = BTreeSet::new();
    let mut issues = BTreeSet::new();
    for r in &rels {
        for n in [&r.from, &r.to] {
            match n.kind.as_str() {
                "requirement" => {
                    requirements.insert(n.clone());
                }
                "jira_issue" => {
                    issues.insert(n.clone());
                }
                _ => {}
            }
        }
    }
    // the Jira records are issues themselves: their own key, type and repositories (BUG-124)
    let items = store.jira_items()?;
    let projects: BTreeSet<String> = items
        .iter()
        .flat_map(|i| {
            [
                i.project.clone(),
                crate::issue_project(&i.key).map(str::to_owned),
            ]
        })
        .flatten()
        .collect();
    let epics: BTreeSet<Node> = items
        .iter()
        .filter(|i| i.is_epic())
        .map(|i| Node::new("jira_issue", &i.key))
        .collect();
    let placed_by_record: BTreeSet<Node> = items
        .iter()
        .filter(|i| !i.repositories.is_empty())
        .map(|i| Node::new("jira_issue", &i.key))
        .collect();
    for i in &items {
        issues.insert(Node::new("jira_issue", &i.key));
    }
    // a value an acquirer calls a Jira key is one only when it has a key's shape and, once the store holds Jira records,
    // belongs to one of their projects: `CA-01` (a criterion) and `PSR-18` (a PHP standard) in a description are not
    let is_issue = |value: &str| {
        crate::is_issue_key(value)
            && (projects.is_empty()
                || crate::issue_project(value).is_some_and(|p| projects.contains(p)))
    };
    // records that name an issue; only a record from outside Jira (an email, a meeting) is business evidence for it
    let mut naming: BTreeMap<Node, Vec<String>> = BTreeMap::new();
    for (id, source, kind, value) in &named {
        if kind == "jira_issue" && is_issue(value) {
            let n = Node::new(kind, value);
            issues.insert(n.clone());
            if source != "jira" {
                naming.entry(n).or_default().push(id.clone());
            }
        }
    }
    let outside_jira: BTreeSet<String> = store
        .list()?
        .into_iter()
        .filter(|s| s.source != "jira")
        .map(|s| s.evidence_id)
        .collect();
    let mut report = Report {
        requirements: requirements.len(),
        issues: issues.len(),
        ..Report::default()
    };

    for req in &requirements {
        let covered = rels.iter().any(|r| {
            r.to == *req
                && r.from.kind == "jira_issue"
                && (r.kind == "implements" || r.kind == "documents")
        });
        if covered {
            continue;
        }
        let evidence = support(touching(&rels, req));
        // the mandate the requirement comes from, and the issues that come from the same mandate
        let sources: Vec<&Node> = touching(&rels, req)
            .filter(|r| r.from == *req && r.kind == "originates_from")
            .map(|r| &r.to)
            .collect();
        let parent = rels
            .iter()
            .find(|r| {
                r.from.kind == "jira_issue"
                    && r.kind == "originates_from"
                    && sources.contains(&&r.to)
            })
            .map(|r| r.from.clone());
        report.gaps.push(Gap {
            kind: GapKind::RequirementWithoutIssue,
            subject: req.clone(),
            detail: format!("ninguna historia implementa ni documenta {}", req.key),
            evidence: evidence.clone(),
        });
        report.proposals.push(Proposal {
            kind: "investigation",
            parent: parent.clone(),
            objective: format!("Cubrir el requisito {} con una historia o justificar que no aplica", req.key),
            rationale: format!(
                "El requisito {} consta en los registros y ninguna historia de Jira lo implementa ni lo documenta",
                req.key
            ),
            affected: vec![req.clone()],
            evidence,
            questions: vec![
                format!("¿Qué historia debe cubrir {}?", req.key),
                "¿Hay una decisión no documentada que lo excluya?".to_owned(),
            ],
        });
        report.proposals.push(Proposal {
            kind: "testing",
            parent,
            objective: format!(
                "Definir los criterios de aceptación y las pruebas de {}",
                req.key
            ),
            rationale: "Un requisito sin historia tampoco tiene criterios ni pruebas".to_owned(),
            affected: vec![req.clone()],
            evidence: support(touching(&rels, req)),
            questions: vec![format!("¿Cómo se verifica {} en la red?", req.key)],
        });
    }

    for issue in &issues {
        let backed = business_backed(issue, &rels, &naming, &outside_jira, 0);
        if !backed {
            report.gaps.push(Gap {
                kind: GapKind::IssueWithoutEvidence,
                subject: issue.clone(),
                detail: format!("ningún registro respalda {}", issue.key),
                evidence: Vec::new(),
            });
            report.proposals.push(Proposal {
                kind: "investigation",
                parent: Some(issue.clone()),
                objective: format!("Encontrar el origen de negocio de {}", issue.key),
                rationale:
                    "La historia no tiene un correo, una reunión ni un mandato que la sostenga"
                        .to_owned(),
                affected: vec![issue.clone()],
                evidence: Vec::new(),
                questions: vec![format!("¿Qué decisión o requisito originó {}?", issue.key)],
            });
        }
        // placed by a relation, or by its own Jira record naming the repository
        let placed = placed_by_record.contains(issue)
            || touching(&rels, issue).any(|r| {
                (r.from.kind == "repository" && r.to == *issue && r.kind == "implements")
                    || (r.from == *issue && r.to.kind == "repository" && r.kind == "affects")
            });
        // an epic (its record says so, or another issue originates from it) is placed through its stories
        let is_epic = epics.contains(issue)
            || rels.iter().any(|r| {
                r.to == *issue && r.from.kind == "jira_issue" && r.kind == "originates_from"
            });
        if !placed && !is_epic {
            let mut evidence = support(touching(&rels, issue));
            evidence.extend(naming.get(issue).cloned().unwrap_or_default());
            evidence.sort();
            evidence.dedup();
            report.gaps.push(Gap {
                kind: GapKind::IssueWithoutRepository,
                subject: issue.clone(),
                detail: format!("ningún repositorio implementa {}", issue.key),
                evidence: evidence.clone(),
            });
            report.proposals.push(Proposal {
                kind: "implementation",
                parent: Some(issue.clone()),
                objective: format!(
                    "Ubicar e implementar {} en el repositorio que corresponda",
                    issue.key
                ),
                rationale:
                    "La historia no tiene un repositorio relacionado: falta la actividad técnica"
                        .to_owned(),
                affected: vec![issue.clone()],
                evidence,
                questions: vec!["¿Qué repositorio y qué componentes cambian?".to_owned()],
            });
        }
    }

    for r in rels.iter().filter(|r| r.kind == "contradicts") {
        report.gaps.push(Gap {
            kind: GapKind::Contradiction,
            subject: r.from.clone(),
            detail: format!(
                "{}:{} contradice {}:{}{}",
                r.from.kind,
                r.from.key,
                r.to.kind,
                r.to.key,
                r.rationale
                    .as_deref()
                    .map(|w| format!(" ({w})"))
                    .unwrap_or_default()
            ),
            evidence: r.support.clone(),
        });
        report.proposals.push(Proposal {
            kind: "blocker",
            parent: [&r.from, &r.to]
                .into_iter()
                .find(|n| n.kind == "jira_issue")
                .cloned(),
            objective: format!(
                "Resolver la contradicción entre {} y {}",
                r.from.key, r.to.key
            ),
            rationale:
                "Dos fuentes dicen cosas distintas; implementar cualquiera de las dos es un riesgo"
                    .to_owned(),
            affected: vec![r.from.clone(), r.to.clone()],
            evidence: r.support.clone(),
            questions: vec![
                "¿Cuál de las dos fuentes es la vigente, y quién lo decide?".to_owned(),
            ],
        });
    }
    report
        .gaps
        .sort_by(|a, b| (a.kind, &a.subject).cmp(&(b.kind, &b.subject)));
    Ok(report)
}

fn support<'a>(rels: impl Iterator<Item = &'a Relation>) -> Vec<String> {
    let mut ids: Vec<String> = rels.flat_map(|r| r.support.iter().cloned()).collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Whether a record from outside Jira supports `issue`: it names the issue, or a relation from the issue resting on
/// records rests on one, or the issue originates from an issue (its epic) that is so supported. Jira describing
/// itself is not business evidence.
fn business_backed(
    issue: &Node,
    rels: &[Relation],
    naming: &BTreeMap<Node, Vec<String>>,
    outside_jira: &BTreeSet<String>,
    depth: u8,
) -> bool {
    if naming.contains_key(issue) {
        return true;
    }
    if depth > 8 {
        return false; // a cycle of epics: stop
    }
    rels.iter()
        .filter(|r| r.from == *issue && r.origin == Origin::Evidence)
        .any(|r| {
            r.support.iter().any(|id| outside_jira.contains(id))
                || (r.kind == "originates_from"
                    && r.to.kind == "jira_issue"
                    && business_backed(&r.to, rels, naming, outside_jira, depth + 1))
        })
}

/// The relations that touch `n`, in either direction.
fn touching<'a>(rels: &'a [Relation], n: &'a Node) -> impl Iterator<Item = &'a Relation> + 'a {
    rels.iter().filter(move |r| r.from == *n || r.to == *n)
}
