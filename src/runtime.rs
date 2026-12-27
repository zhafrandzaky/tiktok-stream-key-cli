use crate::clipboard::{copy_to_clipboard, ClipboardError};
use crate::events::{AppCommand, AppEvent};
use crate::session::{check_source, discover_sources, verify_session};
use crate::tiktok::client::TikTokClient;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

pub fn status_refresh_due(last: Option<Instant>, now: Instant) -> bool {
    match last {
        None => true,
        Some(timestamp) => now.duration_since(timestamp) >= Duration::from_secs(15),
    }
}

pub fn spawn_command(
    command: AppCommand,
    client: Arc<TikTokClient>,
    tx: UnboundedSender<AppEvent>,
) {
    match command {
        AppCommand::CheckSources { task_id } => {
            tokio::spawn(async move {
                let sources = tokio::task::spawn_blocking(discover_sources)
                    .await
                    .unwrap_or_default();
                let mut results = Vec::with_capacity(sources.len());
                for source in sources {
                    let status = check_source(&client, &source).await;
                    results.push((source, status));
                }
                let _ = tx.send(AppEvent::SourcesChecked { task_id, results });
            });
        }
        AppCommand::VerifySource { task_id, source } => {
            tokio::spawn(async move {
                let result = verify_session(&client, source).await;
                let _ = tx.send(AppEvent::SessionVerified { task_id, result });
            });
        }
        AppCommand::LoadTopics { task_id, cookie } => {
            tokio::spawn(async move {
                let result = client.hashtag_list(&cookie).await;
                let _ = tx.send(AppEvent::TopicsLoaded { task_id, result });
            });
        }
        AppCommand::CreateRoom {
            task_id,
            cookie,
            request,
        } => {
            tokio::spawn(async move {
                let result = client.create_room(&cookie, &request).await;
                let _ = tx.send(AppEvent::RoomCreated { task_id, result });
            });
        }
        AppCommand::RefreshStatus { task_id, cookie } => {
            tokio::spawn(async move {
                let result = client.create_info(&cookie).await;
                let _ = tx.send(AppEvent::StatusRefreshed { task_id, result });
            });
        }
        AppCommand::EndStream {
            task_id,
            cookie,
            room_id,
        } => {
            tokio::spawn(async move {
                let result = client.finish_abnormal(&cookie, &room_id).await;
                let _ = tx.send(AppEvent::StreamEnded { task_id, result });
            });
        }
        AppCommand::Copy { label, text } => {
            tokio::spawn(async move {
                let result = tokio::task::spawn_blocking(move || copy_to_clipboard(&text))
                    .await
                    .unwrap_or_else(|error| Err(ClipboardError(error.to_string())));
                let _ = tx.send(AppEvent::CopyFinished { label, result });
            });
        }
        AppCommand::SaveConfig => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn status_refresh_due_false_before_15s_and_true_at_15s() {
        let now = Instant::now();
        let recent = now.checked_sub(Duration::from_secs(10)).unwrap();
        let due_point = now.checked_sub(Duration::from_secs(15)).unwrap();
        assert!(!status_refresh_due(Some(recent), now));
        assert!(status_refresh_due(Some(due_point), now));
        assert!(status_refresh_due(None, now));
    }
}
