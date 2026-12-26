use super::*;
use crate::page_text;

fn read(fetched: fetch::Fetched, address: &str, status: Option<u16>) -> FetchedPage {
    let content_type = fetched.content_type;
    let address = fetched
        .http_response
        .as_ref()
        .map_or(address, |response| response.final_url());
    let body = if page_text::is_text(&page_text::media_type(content_type.as_deref())) {
        page_text::decode(&fetched.bytes, content_type.as_deref(), address, None).source
    } else {
        fetched.body
    };
    FetchedPage {
        status,
        content_type,
        content_disposition: fetched.content_disposition,
        bytes: fetched.bytes,
        body,
        http_response: fetched.http_response,
    }
}

fn status(code: Option<u8>) -> String {
    code.map(|code| format!(" ({code})")).unwrap_or_default()
}

fn feed_failure(failure: fetch::FetchFailure) -> String {
    use fetch::FetchFailure;
    match failure {
        FetchFailure::InputRequired {
            prompt, sensitive, ..
        } => {
            let kind = if sensitive { "sensitive" } else { "interactive" };
            format!("feed refresh requires {kind} input: {prompt}")
        },
        FetchFailure::ClientCertificateRequired { prompt, code, .. } => {
            let status = status(code);
            format!("feed refresh requires a client certificate{status}: {prompt}")
        },
        FetchFailure::CertificateChanged { target, .. } => {
            format!("Gemini certificate changed for {target}; open the source to review it")
        },
        FetchFailure::Failed(error) => error,
        FetchFailure::Cancelled => "cancelled".to_string(),
    }
}

fn page_update(
    request: fetch::FetchRequestId,
    page: PendingPage,
    result: Result<FetchedPage, fetch::FetchFailure>,
) -> Update {
    use fetch::FetchFailure;
    let (node, url) = (page.node, page.owner_url);
    let settled = |url, result| Update::PageFetched {
        request,
        node,
        url,
        result,
    };
    match result {
        Ok(fetched) => settled(url, Ok(fetched)),
        Err(FetchFailure::Failed(error)) => settled(url, Err(error)),
        Err(FetchFailure::ClientCertificateRequired { prompt, code, .. }) if page.identity_used => {
            let status = status(code);
            settled(
                url,
                Err(format!("client certificate rejected{status}: {prompt}")),
            )
        },
        Err(FetchFailure::ClientCertificateRequired {
            url: identity_url,
            prompt,
            ..
        }) => Update::GeminiIdentityRequested {
            request,
            node,
            url,
            identity_url,
            prompt,
        },
        Err(FetchFailure::InputRequired {
            url: input_url,
            prompt,
            sensitive,
        }) => Update::SmolwebInputRequested {
            request,
            node,
            url,
            input_url,
            prompt,
            sensitive,
        },
        Err(FetchFailure::CertificateChanged {
            url: fetch_url,
            target,
            pinned,
            seen,
        }) => Update::GeminiCertificateChanged {
            request,
            node,
            url,
            fetch_url,
            target,
            pinned,
            seen,
        },
        Err(FetchFailure::Cancelled) => Update::PageStopped { request, node, url },
    }
}

fn page_answer(
    request: fetch::FetchRequestId,
    result: Result<fetch::Fetched, fetch::FetchFailure>,
    status: Option<u16>,
    pending: &mut PendingFetches,
) -> Option<Update> {
    let Some(page) = pending.take_page(request) else {
        tracing::warn!("page completion without a pending requester; dropped");
        return None;
    };
    let feed = page.kind == PendingPageKind::Feed;
    let clip = !feed && clip_file_url(&page.owner_url).is_some();
    let result = match status {
        Some(status) if feed || clip => {
            Err(fetch::FetchFailure::Failed(format!("HTTP {status}")))
        },
        _ => result.map(|fetched| {
            if clip {
                pending
                    .clips
                    .open(&page.owner_url, &fetched.bytes)
                    .unwrap_or_else(|why| clip_refusal(&why))
            } else {
                read(fetched, &page.fetch_url, status)
            }
        }),
    };
    let result = match result {
        Err(fetch::FetchFailure::Failed(error)) if clip => pending
            .clips
            .reopen(&page.owner_url, "Its site did not answer")
            .map(|kept| kept.unwrap_or_else(|why| clip_refusal(&why)))
            .ok_or(fetch::FetchFailure::Failed(error)),
        result => result,
    };
    Some(match page.kind {
        PendingPageKind::Page => page_update(request, page, result),
        PendingPageKind::Feed => Update::FeedFetched {
            node: page.node,
            url: page.owner_url,
            result: result.map_err(feed_failure),
        },
        PendingPageKind::Source => Update::PageSourceFetched {
            node: page.node,
            url: page.owner_url,
            result: result.map_err(|failure| failure.to_string()),
        },
    })
}

pub fn update_from_fetch(update: FetchUpdate, pending: &mut PendingFetches) -> Option<Update> {
    match update {
        FetchUpdate::PageProgress(progress) => {
            let Some(pending_page) = pending.page(progress.request) else {
                tracing::warn!(
                    request = progress.request,
                    "page progress without a pending requester; dropped"
                );
                return None;
            };
            if clip_file_url(&pending_page.owner_url).is_some() {
                return None;
            }
            (pending_page.kind == PendingPageKind::Page).then(|| Update::PageStreamed {
                request: progress.request,
                node: pending_page.node,
                url: pending_page.owner_url.clone(),
                response_url: progress.response_url,
                content_type: progress.content_type,
                bytes: progress.bytes,
            })
        },
        FetchUpdate::Page(outcome) => page_answer(outcome.request, outcome.result, None, pending),
        FetchUpdate::ErrorPage(answer) => {
            page_answer(answer.request, Ok(answer.page), Some(answer.status), pending)
        },
        FetchUpdate::RefusedPage(answer) => match pending.take_shown_page(answer.request) {
            Some(page) => Some(Update::PageRefused {
                request: answer.request,
                node: page.node,
                url: page.owner_url,
                refused: answer.refused,
            }),
            None => {
                let why = format!("{} is on a filter list", answer.refused);
                let refused = Err(fetch::FetchFailure::Failed(why));
                page_answer(answer.request, refused, None, pending)
            },
        },
        FetchUpdate::UnreachedPage(answer) => {
            let held = pending.page(answer.request);
            let clip = held.is_some_and(|page| clip_file_url(&page.owner_url).is_some());
            let page = match clip {
                true => None,
                false => pending.take_shown_page(answer.request),
            };
            match page {
                Some(page) => Some(Update::PageUnreached {
                    request: answer.request,
                    node: page.node,
                    url: page.owner_url,
                    page: crate::content::Unreached {
                        address: answer.url,
                        why: answer.why,
                    },
                }),
                None => {
                    let failed = Err(fetch::FetchFailure::Failed(answer.why.to_string()));
                    page_answer(answer.request, failed, None, pending)
                },
            }
        },
        FetchUpdate::Favicon(outcome) => {
            let Some(pending_favicon) = pending.take_favicon(outcome.request) else {
                tracing::warn!(
                    request = outcome.request,
                    "favicon completion without a pending requester; dropped"
                );
                return None;
            };
            match outcome.result {
                Err(error) => {
                    tracing::debug!(request = outcome.request, url = %pending_favicon.owner_url, %error, "best-effort favicon fetch failed");
                    None
                },
                Ok(bytes) => Some(Update::FaviconFetched {
                    node: pending_favicon.node,
                    owner_url: pending_favicon.owner_url,
                    bytes,
                }),
            }
        },
        FetchUpdate::Submission(outcome) => {
            let Some(source) = pending.submissions.remove(&outcome.request) else {
                tracing::warn!(
                    request = outcome.request,
                    "submission completion without a pending requester; dropped"
                );
                return None;
            };
            let result = outcome
                .result
                .map(|answer| match answer {
                    fetch::SubmissionAnswer::Success(fetched) => {
                        crate::action::SmolwebSubmissionReceipt::Success(read(
                            fetched,
                            &outcome.url,
                            None,
                        ))
                    },
                    fetch::SubmissionAnswer::Redirect(target) => {
                        crate::action::SmolwebSubmissionReceipt::Redirect(target)
                    },
                })
                .map_err(|error| error.to_string());
            Some(Update::SmolwebSubmitted {
                request: outcome.request,
                source,
                target: outcome.url,
                result,
            })
        },
        _ => None,
    }
}
