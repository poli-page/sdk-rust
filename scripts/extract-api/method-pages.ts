// Build per-method reference pages: the methods and their params from the
// census (contract.ts), signatures, types and docs from the rustdoc JSON.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { foldName, type Census, type ReferenceMethod } from './contract.js';
import {
  docSummary,
  firstSentence,
  getItem,
  renderType,
  type Item,
  type RustdocCrate,
  type TypeArgs,
  type TypeNode,
} from './rustdoc-types.js';

// Error tables: what each method can return, from `src/` (client.rs,
// render.rs, documents.rs, fs.rs) and the API spec's routes. Every code must
// be in the census; `buildMethodPages` checks it.

// Every HTTP call: `Error::Timeout` / `Error::Connection` (client.rs).
const TRANSPORT = ['timeout', 'network_error'];
// Every `/v1/*` route: a non-`pp_` bearer goes the session path and gets
// MISSING_API_KEY; a purged org refuses all; a BYO org whose role cannot be
// assumed gets STORAGE_ACCESS_DENIED; INTERNAL_ERROR is a 5xx, a non-JSON
// error body or a JSON response of an unexpected shape.
const ANY_V1_CALL = ['MISSING_API_KEY', 'INVALID_API_KEY', 'ORGANIZATION_PURGED', 'STORAGE_ACCESS_DENIED', 'INTERNAL_ERROR'];
// Org-state gates on writes (any method but GET).
const WRITE_GATES = ['ORGANIZATION_PAYMENT_GRACE', 'ORGANIZATION_CANCELLED', 'ORGANIZATION_MIGRATING'];
// A 2xx whose body is not JSON, from a method that expects JSON (client.rs).
const JSON_ANSWER = ['invalid_response'];
// `POST /v1/render`. No ENVIRONMENT_MISMATCH: `RenderInput` sends no
// `environment`. RATE_LIMIT_EXCEEDED throttles `/v1/render*` only.
const RENDER = [
  'VALIDATION_ERROR', 'MISSING_DATA', 'MISSING_TEMPLATE_SLUG', 'PROJECT_REQUIRED_FOR_DOCUMENT',
  'TEMPLATE_ERROR', 'TEMPLATE_UNSAFE', 'EMPTY_DOCUMENT', 'PROJECT_NOT_FOUND', 'PROJECT_NOT_IN_ENVIRONMENT', 'TEMPLATE_NOT_FOUND',
  'RENDER_BODY_TOO_LARGE', 'DOCUMENT_TOO_LARGE', 'UNSUPPORTED_FEATURE', 'QUOTA_EXCEEDED', 'OVERAGE_CAP_EXCEEDED',
  'RATE_LIMIT_EXCEEDED', 'PUBLISH_IN_PROGRESS', 'RENDER_TIMEOUT',
  ...WRITE_GATES, ...ANY_V1_CALL, ...TRANSPORT, ...JSON_ANSWER,
];
// The presigned-URL fetch after the render (`Error::Download`).
const RENDER_THEN_DOWNLOAD = [...RENDER, 'DOWNLOAD_FAILED'];
// `GET /v1/documents/:id` and `/preview`: reads, so no write gate.
const DOCUMENT_READ = ['DOCUMENT_NOT_FOUND', 'FORBIDDEN', 'DOCUMENT_GONE', ...ANY_V1_CALL, ...TRANSPORT];

// `POST /v1/preview`: the render's codes, without the quota's (nothing is stored)
// and without `invalid_response` (the answer is HTML).
const NOT_IN_PREVIEW = ['QUOTA_EXCEEDED', 'OVERAGE_CAP_EXCEEDED', ...JSON_ANSWER];
const PREVIEW = RENDER.filter((code) => !NOT_IN_PREVIEW.includes(code));
// `GET /v1/me`: a read with no storage behind it. The codes `whoami`'s doc
// comment names which the census has, and those of any call.
const WHOAMI = [
  'API_KEY_EXPIRED', 'ACCOUNT_DELETION_SCHEDULED', 'VALIDATION_ERROR',
  ...ANY_V1_CALL.filter((code) => code !== 'STORAGE_ACCESS_DENIED'), ...TRANSPORT, ...JSON_ANSWER,
];
// `POST /v1/integrity/verify`: a value that is not 64 lowercase hex characters gets VALIDATION_ERROR.
const VERIFY = ['VALIDATION_ERROR', 'FORBIDDEN', ...ANY_V1_CALL, ...TRANSPORT, ...JSON_ANSWER];

const ERROR_CODES: Readonly<Record<string, readonly string[]>> = {
  'render.pdf': RENDER_THEN_DOWNLOAD,
  'render.pdfStream': RENDER_THEN_DOWNLOAD,
  'render.document': RENDER,
  'render.preview': PREVIEW,
  'documents.get': [...DOCUMENT_READ, ...JSON_ANSWER],
  'documents.preview': DOCUMENT_READ,
  'documents.thumbnails': [
    'DOCUMENT_NOT_FOUND', 'FORBIDDEN', 'DOCUMENT_GONE', 'THUMBNAILS_NOT_AVAILABLE', 'VALIDATION_ERROR',
    'UNSUPPORTED_FEATURE',
    'QUOTA_EXCEEDED', 'OVERAGE_CAP_EXCEEDED', ...WRITE_GATES, ...ANY_V1_CALL, ...TRANSPORT, ...JSON_ANSWER,
  ],
  // No DOCUMENT_GONE: deleting a deleted document answers 204.
  'documents.delete': [
    'DOCUMENT_NOT_FOUND', 'FORBIDDEN', 'ENVIRONMENT_PROTECTED', ...WRITE_GATES, ...ANY_V1_CALL, ...TRANSPORT,
  ],
  // `GET /v1/documents/:id/proof`. Also answers for a deleted document, so no DOCUMENT_GONE.
  'documents.proof': [
    'DOCUMENT_NOT_FOUND', 'FORBIDDEN', 'VALIDATION_ERROR', 'PROOF_NOT_AVAILABLE', 'PROOF_SIGNING_UNAVAILABLE',
    ...ANY_V1_CALL, ...TRANSPORT, ...JSON_ANSWER,
  ],
  'documents.verify': VERIFY,
  // The hash is computed here, then `verify`.
  'documents.verifyBytes': VERIFY,
  // io_error: the path is missing, not a regular file, or cannot be read (`Error::Read`, no request sent).
  'documents.verifyFile': ['io_error', ...VERIFY],
  'auth.whoami': WHOAMI,
  // io_error: creating a directory, or creating, writing or renaming the
  // temporary file failed (fs.rs).
  render_to_file: [...RENDER_THEN_DOWNLOAD, 'io_error'],
};

// Methods whose example is not `examples/<slug>.rs`.
const SHARED_EXAMPLES: Readonly<Record<string, string>> = {
  'documents.verifyBytes': 'documents-verify',
  'documents.verifyFile': 'documents-verify',
};

export function buildMethodPages(
  td: RustdocCrate,
  census: Census,
  methods: readonly ReferenceMethod[],
  repoRoot: string,
): Array<{ slug: string; mdx: string }> {
  const defined = new Set([...Object.keys(census.apiCodes), ...census.sdkCodes]);
  return methods.map((method) => {
    const errorCodes = ERROR_CODES[method.key];
    if (!errorCodes) {
      throw new Error(`extractor: ${method.displayName} has no error table in method-pages.ts`);
    }
    const unknown = errorCodes.filter((code) => !defined.has(code));
    if (unknown.length > 0) {
      throw new Error(`extractor: ${method.displayName} lists codes the census does not have: ${unknown.join(', ')}`);
    }
    const file = `${SHARED_EXAMPLES[method.key] ?? method.slug}.rs`;
    const example = readFileSync(join(repoRoot, 'examples', file), 'utf8');
    return { slug: method.slug, mdx: renderMethodPage(td, census, method, errorCodes, example) };
  });
}

interface ParamRow {
  readonly name: string;
  readonly type: string;
  readonly required: boolean;
  readonly description: string;
}

const UNDOCUMENTED = '(see method docs)';

// `T` of an `Option<T>`, otherwise the type itself.
function unwrapOption(type: TypeNode): TypeNode {
  if (!('resolved_path' in type)) return type;
  const { path, args } = (type as { resolved_path: { path: string; args?: TypeArgs | null } }).resolved_path;
  return path.split('::').at(-1) === 'Option' ? (args?.angle_bracketed?.args[0]?.type ?? type) : type;
}

// The struct of this crate a type names, if it names one.
function structOf(td: RustdocCrate, type: TypeNode): Item | undefined {
  if (!('resolved_path' in type)) return undefined;
  const item = getItem(td, (type as { resolved_path: { id: number } }).resolved_path.id);
  return item?.inner.struct ? item : undefined;
}

// A doc comment's first paragraph as plain text, which ParamsTable shows.
function plainDoc(docs: string | null | undefined): string {
  const text = docSummary(docs).replace(/\[`([^\]]*)`\]/g, '$1').replace(/`/g, '');
  return text || UNDOCUMENTED;
}

function row(name: string, type: TypeNode, required: boolean, docs?: string | null): ParamRow {
  return { name, type: renderType(type), required, description: plainDoc(docs) };
}

// The rows of the params table: the census's params, each found in the
// signature (as an argument, an options type or a field of an input struct),
// then the per-call options of a struct so listed, then the arguments with no
// row yet.
function paramRows(td: RustdocCrate, census: Census, method: ReferenceMethod): ParamRow[] {
  const inputs = method.item.inner.function!.sig.inputs.filter(([name]) => name !== 'self');
  const used = new Set<string>();
  const fields = inputs.flatMap(([input, type]) => {
    const kind = structOf(td, type)?.inner.struct!.kind;
    const ids = typeof kind === 'object' ? (kind.plain?.fields ?? []) : [];
    return ids.map((id) => ({ input, field: getItem(td, id)! }));
  });
  const fieldRow = ({ input, field }: (typeof fields)[number], required: boolean): ParamRow => {
    used.add(input);
    return row(`${input}.${field.name}`, field.inner.struct_field!, required, field.docs);
  };
  const argumentRow = ([name, type]: [string, TypeNode], required: boolean): ParamRow => {
    used.add(name);
    const options = unwrapOption(type);
    return row(name, type, required, structOf(td, options)?.docs);
  };

  const rows = method.params.map(({ name, required }) => {
    const argument = inputs.find(([input, type]) => {
      const options = structOf(td, unwrapOption(type))?.name;
      return foldName(input) === foldName(name) || (options != null && census.optionsParams[options] === name);
    });
    if (argument) return argumentRow(argument, required);
    const field = fields.find(({ field }) => foldName(field.name!) === foldName(name));
    if (field) return fieldRow(field, required);
    throw new Error(`extractor: ${method.displayName} has no param ${name} of the census`);
  });
  const perCall = fields.filter(
    ({ input, field }) =>
      used.has(input) && census.localParams.some((name) => foldName(name) === foldName(field.name!)),
  );
  rows.push(...perCall.map((field) => fieldRow(field, false)));
  const others = inputs.filter(([name]) => !used.has(name));
  rows.push(...others.map((input) => argumentRow(input, true)));
  return rows;
}

function renderMethodPage(
  td: RustdocCrate,
  census: Census,
  method: ReferenceMethod,
  errorCodes: readonly string[],
  example: string,
): string {
  const { item, displayName } = method;
  const fn = item.inner.function!;
  const summary = docSummary(item.docs);
  const lede = summary || `${displayName} method.`;
  const descLine = frontmatterString(firstSentence(summary) || `${displayName} method.`);
  const signature = renderSignature(displayName, fn);

  const params = paramRows(td, census, method);
  const parametersBlock = params.length === 0
    ? ''
    : `\n## Parameters\n\n<ParamsTable params={${JSON.stringify(params)}} />\n`;

  const returnType = renderType(fn.sig.output);
  const returnsBlock = returnType === '()'
    ? ''
    : `\n## Returns\n\n\`${returnType}\`\n`;

  const errorsBlock = errorCodes.length === 0
    ? ''
    : `\n## Errors\n\n<ErrorTable errors={${JSON.stringify(
        errorCodes.map((code) => ({
          code,
          when: 'See [errors](../../../production/errors/) for the full description.',
        })),
      )}} />\n`;

  return `---
title: ${displayName}
description: ${descLine}
sidebar:
  label: ${displayName}
---

import MethodSignature from '@preset/components/MethodSignature.astro';
import ParamsTable from '@preset/components/ParamsTable.astro';
import ErrorTable from '@preset/components/ErrorTable.astro';

<MethodSignature lang="rust" code={\`${signature}\`} />

${lede}
${parametersBlock}${returnsBlock}${errorsBlock}
## Example

\`\`\`rust
${example.trimEnd()}
\`\`\`

## See also
- [Errors](../../../production/errors/)
- [Configuration](../../../concepts/configuration/)
`;
}

function renderSignature(
  displayName: string,
  fn: NonNullable<Item['inner']['function']>,
): string {
  const inputs: string[] = [];
  for (const [name, type] of fn.sig.inputs) {
    if (name === 'self') {
      inputs.push(renderSelf(type));
    } else {
      inputs.push(`${name}: ${renderType(type)}`);
    }
  }
  const ret = renderType(fn.sig.output);
  const asyncKw = fn.header.is_async ? 'async ' : '';
  return `${asyncKw}fn ${displayName}(${inputs.join(', ')}) -> ${ret}`;
}

function renderSelf(type: TypeNode): string {
  // `self` shows up in rustdoc as a borrowed_ref over `Self` (or owned).
  if ('borrowed_ref' in type) {
    const r = (type as { borrowed_ref: { is_mutable: boolean } }).borrowed_ref;
    return r.is_mutable ? '&mut self' : '&self';
  }
  return 'self';
}

// A quoted YAML string: a doc sentence may hold `: `.
function frontmatterString(s: string): string {
  return JSON.stringify(s.replace(/\n/g, ' ').slice(0, 150));
}
