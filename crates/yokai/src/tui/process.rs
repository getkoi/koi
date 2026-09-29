//! Compact run topology. Every state comes from supervisor events.
use super::*;

pub(super) fn render(f: &mut Frame, s: &UiState, area: Rect, th: &Theme) {
    if let Some(mode) = s.cur_recovery {
        f.render_widget(
            Paragraph::new(format!(
                "Recovery · {}\n{}\nThe driver will verify the result before continuing.",
                mode.as_str(),
                s.status
            ))
            .wrap(Wrap { trim: false })
            .block(
                Block::bordered()
                    .title(" Recovery ")
                    .border_style(fg(th.halt)),
            ),
            area,
        );
        return;
    }
    let slots = Layout::horizontal([
        Constraint::Ratio(1, 3),
        Constraint::Length(3),
        Constraint::Ratio(1, 3),
        Constraint::Length(3),
        Constraint::Ratio(1, 3),
    ])
    .split(area);
    for (index, (act, label, color, purpose)) in [
        (Act::Plan, "PLAN", th.plan, "Scope and approach"),
        (Act::Build, "BUILD", th.build, "Implement and verify"),
        (Act::Seal, "SEAL", th.seal, "Record the deliverable"),
    ]
    .into_iter()
    .enumerate()
    {
        let active = s.cur_act == Some(act) && s.drive == DriveUi::Live;
        let completed = s.drive == DriveUi::Complete
            || match act {
                Act::Plan => matches!(s.cur_act, Some(Act::Build | Act::Seal)),
                Act::Build => s.cur_act == Some(Act::Seal),
                Act::Seal => s.drive == DriveUi::Complete,
            };
        let state =
            if s.cur_act == Some(act) && matches!(s.drive, DriveUi::Stopped | DriveUi::Halted) {
                "■ stopped"
            } else if active {
                "● active"
            } else if completed {
                "✓ complete"
            } else {
                "○ pending"
            };
        let detail = if act == Act::Build {
            if let Some(roster) = &s.swarm {
                let done = roster
                    .rows
                    .iter()
                    .filter(|row| row.status == RosterStatus::Done)
                    .count();
                format!("Workers  {done}/{} complete", roster.rows.len())
            } else if let Some((iteration, maximum)) = s.cur_iter {
                format!(
                    "Iteration {iteration} / {}",
                    maximum.map_or_else(|| "∞".into(), |limit| limit.to_string())
                )
            } else {
                "Checks + review".into()
            }
        } else if active {
            s.active_agent
                .as_deref()
                .unwrap_or(&s.cfg.agent)
                .to_string()
        } else {
            String::new()
        };
        let ink = if active || completed { color } else { th.mute };
        f.render_widget(
            Paragraph::new(vec![
                Line::styled(state, bold(ink)),
                Line::styled(purpose, fg(th.agent)),
                Line::styled(detail, fg(th.mute)),
            ])
            .wrap(Wrap { trim: false })
            .block(
                Block::bordered()
                    .title(format!(" {label} "))
                    .border_style(fg(ink))
                    .padding(ratatui::widgets::Padding::horizontal(1)),
            ),
            slots[index * 2],
        );
        if index < 2 {
            let arrow = slots[index * 2 + 1];
            f.render_widget(
                Paragraph::new(" → ").style(fg(ink)),
                Rect::new(arrow.x, arrow.y + arrow.height / 2, arrow.width, 1),
            );
        }
    }
}
