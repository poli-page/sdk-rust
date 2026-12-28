// Build the reference/errors.mdx page: every code of the census, the API's
// grouped by HTTP status, those the SDK raises itself apart.

import type { Census } from './contract.js';

// What the page says of each code, in the order of its tables. The build fails
// on a code of the census which has no text here, and on a text of no code.
const SDK_TEXTS: Readonly<Record<string, string>> = {
  invalid_options: 'Builder validation failed: `apiKey is required` for a missing or empty api_key, or a malformed base_url. Returned synchronously from build().',
  network_error: '`Network request failed`: DNS, connection or TLS failure, or the connection dropped before or while the answer was read. Retryable.',
  timeout: '`Request timed out after <ms>ms`: per-attempt timeout exceeded, body included. Retryable.',
  aborted: '`Request was aborted`: future was dropped or externally cancelled. Not retryable.',
  DOWNLOAD_FAILED: 'Presigned-URL second-hop fetch failed: `Failed to download PDF: HTTP <status>`, or `Failed to download PDF: network error` or `Failed to download PDF: timeout` without a status. Never retried, whatever the status.',
  invalid_response: '`Invalid response: HTTP <status> body is not JSON`: a 2xx answer whose body is not JSON, with the real status and request id. Not retryable.',
  io_error: '`Failed to write PDF: <path>: <reason>`: render_to_file could not write the file, or its target is not a regular file or is read-only; the target is left as it was. Or `Failed to read file: <path>: <reason>` (`Error::Read`): documents.verify_file could not read the path, which is missing, not a regular file or unreadable; no request is sent. No status, not retryable.',
};

const API_TEXTS: Readonly<Record<string, string>> = {
  MISSING_API_KEY: 'No API key in the request.',
  INVALID_API_KEY: 'The API key is malformed, revoked, or its environment or service account was deleted or disabled.',
  API_KEY_EXPIRED: 'The API key\'s expiry has passed. Create a new key in the dashboard and update POLI_PAGE_API_KEY.',
  ORGANIZATION_DELETION_SCHEDULED: 'The organization is scheduled for deletion (401). Not retried.',
  ACCOUNT_DELETION_SCHEDULED: 'The account is scheduled for deletion (401). Not retried.',
  FORBIDDEN: 'The key does not have access to the requested resource.',
  PROJECT_OUT_OF_SCOPE: 'The key is restricted to other projects than the one rendered. Use a key that includes the project.',
  PROJECT_ROLE_REQUIRED: 'Your role on this restricted project is too low for the call; the body names requiredRole. Ask a maintainer of the project, or an owner or admin, for it.',
  PROJECT_ACCESS_REQUIRES_PRO: 'Project-level access needs the Pro plan or above.',
  ENVIRONMENT_PROTECTED: 'The key\'s environment is protected against this operation.',
  THUMBNAILS_NOT_AVAILABLE: 'The organization\'s plan does not include thumbnails.',
  ORGANIZATION_PAYMENT_GRACE: 'The organization is in its payment grace period.',
  ORGANIZATION_CANCELLED: 'The organization has been cancelled.',
  ORGANIZATION_PURGED: 'The organization has been purged.',
  PROJECT_NOT_FOUND: 'No project matches the `project` slug.',
  ENVIRONMENT_NOT_FOUND: 'The environment does not exist (404). Not retried.',
  PROJECT_NOT_IN_ENVIRONMENT: 'The project is not published in the key\'s environment.',
  TEMPLATE_NOT_FOUND: 'No template matches the `template` slug in the published project.',
  DOCUMENT_NOT_FOUND: 'No stored document matches the supplied id.',
  NOT_FOUND: 'Generic 404: no resource matched the request.',
  DOCUMENT_GONE: 'The document existed but has been deleted (410).',
  PROOF_NOT_AVAILABLE: 'No hash was recorded for the document, so documents.proof has no proof to give (404). Not retried.',
  VALIDATION_ERROR: 'The request body failed validation, including unknown fields.',
  MISSING_DATA: 'Request body lacks the required `data` field.',
  MISSING_TEMPLATE_SLUG: 'Template slug is missing.',
  PROJECT_REQUIRED_FOR_DOCUMENT: 'Storing a document requires a `project`.',
  ENVIRONMENT_MISMATCH: 'The request targets an environment other than the key\'s.',
  TEMPLATE_ERROR: 'The template failed to render with the supplied data.',
  TEMPLATE_UNSAFE: 'The template, a partial or an SVG asset holds an injection attempt; `detail` names it. Not retried.',
  EMPTY_DOCUMENT: 'The render produced a document with no pages.',
  RENDER_BODY_TOO_LARGE: 'The render request body exceeds the size limit (413).',
  DOCUMENT_TOO_LARGE: 'The rendered document exceeds the size limit (413).',
  UNSUPPORTED_FEATURE: 'The document uses something the renderer does not support, named in the message (422). Not retried.',
  RATE_LIMIT_EXCEEDED: 'Too many requests in the rate-limit window (429). Retryable.',
  QUOTA_EXCEEDED: 'The organization exceeded its monthly quota (429). Not retried.',
  OVERAGE_CAP_EXCEEDED: 'The organization exceeded its overage cap (429). Not retried.',
  INTERNAL_ERROR: 'The API returned 5xx, or an error answer whose body is not JSON or broke off while it was read (its real status, message `HTTP <status>`). Retryable for a 5xx or 429.',
  STORAGE_ERROR: 'Document storage failed (500). Retryable.',
  TEMPLATE_HTML_MISSING: 'The template\'s HTML is missing (500). Retryable.',
  STORAGE_ACCESS_DENIED: 'The organization\'s own storage bucket refuses access (502). Not retried.',
  PUBLISH_IN_PROGRESS: 'A publish holds the project in this environment (503, with `Retry-After`). Retryable.',
  ORGANIZATION_MIGRATING: 'The organization is being migrated (503). Retryable.',
  PROOF_SIGNING_UNAVAILABLE: 'The API cannot sign the proof right now (503). Retryable like any 5xx.',
  RENDER_TIMEOUT: 'The render did not finish in time (504). Retryable.',
};

// An API code the SDK also raises itself, listed in both places.
const ALSO_SDK_RAISED: Readonly<Record<string, string>> = {
  INTERNAL_ERROR: 'A 2xx JSON body of an unexpected shape, or another internal invariant tripped.',
};

const SECTIONS: ReadonlyArray<{ title: string; statuses: readonly number[] }> = [
  { title: 'Authentication', statuses: [401] },
  { title: 'Access, billing and lifecycle', statuses: [403] },
  { title: 'Not found and gone', statuses: [404, 410] },
  { title: 'Validation', statuses: [400, 413, 422] },
  { title: 'Rate and quota', statuses: [429] },
  { title: 'Server', statuses: [500, 502, 503, 504] },
];

interface Section {
  readonly title: string;
  readonly rows: ReadonlyArray<{ code: string; when: string }>;
}

function checkTexts(texts: Readonly<Record<string, string>>, codes: readonly string[]): void {
  const missing = codes.filter((code) => !(code in texts));
  const extra = Object.keys(texts).filter((code) => !codes.includes(code));
  if (missing.length > 0 || extra.length > 0) {
    throw new Error(
      `extractor: errors-page.ts has no text for [${missing.join(', ')}] and a text of no code for [${extra.join(', ')}]`,
    );
  }
}

function errorSections(census: Census): Section[] {
  checkTexts(SDK_TEXTS, census.sdkCodes);
  checkTexts(API_TEXTS, Object.keys(census.apiCodes));
  const statuses = SECTIONS.flatMap((section) => section.statuses);
  const homeless = Object.entries(census.apiCodes).filter(([, status]) => !statuses.includes(status));
  if (homeless.length > 0) {
    throw new Error(`extractor: errors-page.ts has no section for ${homeless.join('; ')}`);
  }
  const rows = (texts: Readonly<Record<string, string>>) =>
    Object.entries(texts).map(([code, when]) => ({ code, when }));
  return [
    { title: 'SDK-internal', rows: [...rows(SDK_TEXTS), ...rows(ALSO_SDK_RAISED)] },
    ...SECTIONS.map(({ title, statuses }) => ({
      title,
      rows: rows(API_TEXTS).filter(({ code }) => statuses.includes(census.apiCodes[code]!)),
    })),
  ];
}

// Each code once, in the page's order.
export function errorCodes(census: Census): string[] {
  return [...new Set(errorSections(census).flatMap((section) => section.rows.map(({ code }) => code)))];
}

export function buildErrorsPage(census: Census): string {
  const tables = errorSections(census)
    .map(({ title, rows }) => `## ${title}\n\n<ErrorTable errors={${JSON.stringify(rows)}} />\n`)
    .join('\n');
  return `---
title: Errors
description: All error codes raised by Error, grouped by source.
---

import ErrorTable from '@preset/components/ErrorTable.astro';

Every fallible operation in the crate returns \`Result<T, poli_page::Error>\`. SDK-internal codes are lowercase; codes from the API are uppercase.

${tables}`;
}
