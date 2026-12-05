// Build the reference/errors.mdx page — canonical error tables, grouped by
// source. v0.1 hard-codes the codes (they're a small fixed list and we want
// the convention shared across SDKs).

export function buildErrorsPage(): string {
  return `---
title: Errors
description: All error codes raised by Error, grouped by source.
---

import ErrorTable from '@preset/components/ErrorTable.astro';

Every fallible operation in the crate returns \`Result<T, poli_page::Error>\`. SDK-internal codes are lowercase; codes from the API are uppercase.

## SDK-internal

<ErrorTable errors={[{"code":"invalid_options","when":"Builder validation failed: \`apiKey is required\` for a missing or empty api_key, or a malformed base_url. Returned synchronously from build()."},{"code":"network_error","when":"\`Network request failed\`: DNS, connection or TLS failure, or the connection dropped before or while the answer was read. Retryable."},{"code":"timeout","when":"\`Request timed out after <ms>ms\`: per-attempt timeout exceeded, body included. Retryable."},{"code":"aborted","when":"\`Request was aborted\`: future was dropped or externally cancelled. Not retryable."},{"code":"DOWNLOAD_FAILED","when":"Presigned-URL second-hop fetch failed: \`Failed to download PDF: HTTP <status>\`, or \`Failed to download PDF: network error\` or \`Failed to download PDF: timeout\` without a status. Never retried, whatever the status."},{"code":"invalid_response","when":"\`Invalid response: HTTP <status> body is not JSON\`: a 2xx answer whose body is not JSON, with the real status and request id. Not retryable."},{"code":"io_error","when":"\`Failed to write PDF: <path>: <reason>\`: render_to_file could not write the file, or its target is not a regular file or is read-only; the target is left as it was. Or \`Failed to read file: <path>: <reason>\` (\`Error::Read\`): documents.verify_file could not read the path, which is missing, not a regular file or unreadable; no request is sent. No status, not retryable."},{"code":"INTERNAL_ERROR","when":"A 2xx JSON body of an unexpected shape, or another internal invariant tripped."}]} />

## Authentication

<ErrorTable errors={[{"code":"MISSING_API_KEY","when":"No API key in the request."},{"code":"INVALID_API_KEY","when":"The API key is malformed, revoked, or its environment or service account was deleted or disabled."},{"code":"API_KEY_EXPIRED","when":"The API key's expiry has passed. Create a new key in the dashboard and update POLI_PAGE_API_KEY."}]} />

## Access, billing and lifecycle

<ErrorTable errors={[{"code":"FORBIDDEN","when":"The key does not have access to the requested resource."},{"code":"PROJECT_OUT_OF_SCOPE","when":"The key is restricted to other projects than the one rendered. Use a key that includes the project."},{"code":"PROJECT_ROLE_REQUIRED","when":"Your role on this restricted project is too low for the call; the body names requiredRole. Ask a maintainer of the project, or an owner or admin, for it."},{"code":"PROJECT_ACCESS_REQUIRES_PRO","when":"Project-level access needs the Pro plan or above."},{"code":"ENVIRONMENT_PROTECTED","when":"The key's environment is protected against this operation."},{"code":"THUMBNAILS_NOT_AVAILABLE","when":"The organization's plan does not include thumbnails."},{"code":"ORGANIZATION_PAYMENT_GRACE","when":"The organization is in its payment grace period."},{"code":"ORGANIZATION_CANCELLED","when":"The organization has been cancelled."},{"code":"ORGANIZATION_PURGED","when":"The organization has been purged."}]} />

## Not found

<ErrorTable errors={[{"code":"PROJECT_NOT_FOUND","when":"No project matches the \`project\` slug."},{"code":"PROJECT_NOT_IN_ENVIRONMENT","when":"The project is not published in the key's environment."},{"code":"TEMPLATE_NOT_FOUND","when":"No template matches the \`template\` slug in the published project."},{"code":"DOCUMENT_NOT_FOUND","when":"No stored document matches the supplied id."},{"code":"NOT_FOUND","when":"Generic 404: no resource matched the request."},{"code":"DOCUMENT_GONE","when":"The document existed but has been deleted (410)."},{"code":"PROOF_NOT_AVAILABLE","when":"No hash was recorded for the document, so documents.proof has no proof to give (404). Not retried."}]} />

## Validation

<ErrorTable errors={[{"code":"VALIDATION_ERROR","when":"The request body failed validation, including unknown fields."},{"code":"MISSING_DATA","when":"Request body lacks the required \`data\` field."},{"code":"MISSING_TEMPLATE_SLUG","when":"Template slug is missing."},{"code":"PROJECT_REQUIRED_FOR_DOCUMENT","when":"Storing a document requires a \`project\`."},{"code":"ENVIRONMENT_MISMATCH","when":"The request targets an environment other than the key's."},{"code":"TEMPLATE_ERROR","when":"The template failed to render with the supplied data."},{"code":"TEMPLATE_UNSAFE","when":"The template, a partial or an SVG asset holds an injection attempt; \`detail\` names it. Not retried."},{"code":"EMPTY_DOCUMENT","when":"The render produced a document with no pages."},{"code":"RENDER_BODY_TOO_LARGE","when":"The render request body exceeds the size limit (413)."},{"code":"DOCUMENT_TOO_LARGE","when":"The rendered document exceeds the size limit (413)."}]} />

## Rate and quota

<ErrorTable errors={[{"code":"RATE_LIMIT_EXCEEDED","when":"Too many requests in the rate-limit window (429). Retryable."},{"code":"QUOTA_EXCEEDED","when":"The organization exceeded its monthly quota (429). Not retried."},{"code":"OVERAGE_CAP_EXCEEDED","when":"The organization exceeded its overage cap (429). Not retried."}]} />

## Server

<ErrorTable errors={[{"code":"INTERNAL_ERROR","when":"The API returned 5xx, or an error answer whose body is not JSON or broke off while it was read (its real status, message \`HTTP <status>\`). Retryable for a 5xx or 429."},{"code":"STORAGE_ACCESS_DENIED","when":"The organization's own storage bucket refuses access (502). Not retried."},{"code":"PUBLISH_IN_PROGRESS","when":"A publish holds the project in this environment (503, with \`Retry-After\`). Retryable."},{"code":"ORGANIZATION_MIGRATING","when":"The organization is being migrated (503). Retryable."},{"code":"PROOF_SIGNING_UNAVAILABLE","when":"The API cannot sign the proof right now (503). Retryable like any 5xx."},{"code":"RENDER_TIMEOUT","when":"The render did not finish in time (504). Retryable."}]} />
`;
}
