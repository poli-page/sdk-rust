// The census: the methods, params and codes of the Poli Page API contract
// (`contract.json` of the commit `api-contract.pin` names) and this SDK's
// `surface.map`. The reference takes its names from it; signatures, types and
// doc comments come from rustdoc.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout } from 'node:timers/promises';
import { findMethodOn, findTopLevelFunction, type Item, type RustdocCrate } from './rustdoc-types.js';

export interface ContractParam {
  readonly name: string;
  readonly required: boolean;
}

export interface Census {
  readonly methods: ReadonlyArray<{ readonly method: string; readonly route: string; readonly params: readonly ContractParam[] }>;
  // The codes each route answers.
  readonly routeErrors: ReadonlyArray<{ readonly method: string; readonly route: string; readonly code: string }>;
  // Methods with no route of their own (`documents.verifyBytes`).
  readonly localHelpers: readonly string[];
  // Per-call options which never reach the API, so no method lists them.
  readonly localParams: readonly string[];
  // The codes the API answers, those it only reserves included: code → status.
  readonly apiCodes: Readonly<Record<string, number>>;
  // The codes only an SDK raises.
  readonly sdkCodes: readonly string[];
  // `surface.map`: namespace → Rust types, options type → the param it is.
  readonly types: Readonly<Record<string, readonly string[]>>;
  readonly optionsParams: Readonly<Record<string, string>>;
}

const MIRROR = 'https://raw.githubusercontent.com/poli-page/api-contract';

// `POLI_CONTRACT` names a local `contract.json`; without it, the pinned one is
// downloaded.
async function readContract(repoRoot: string): Promise<string> {
  const path = process.env.POLI_CONTRACT;
  if (path) return readFileSync(path, 'utf8');
  const sha = readFileSync(join(repoRoot, 'api-contract.pin'), 'utf8').split(/\s+/)[0];
  const url = `${MIRROR}/${sha}/contract.json`;
  const response = await fetchRetried(url);
  if (!response.ok) throw new Error(`extractor: ${url}: HTTP ${response.status}`);
  return response.text();
}

// A network error, a 429 or a 5xx is tried again for a minute, as in the workflows.
async function fetchRetried(url: string, retries = 12): Promise<Response> {
  const response = await fetch(url).catch((error: unknown) => {
    if (retries === 0) throw error;
  });
  if (response && (retries === 0 || (response.status !== 429 && response.status < 500))) return response;
  await setTimeout(5000);
  return fetchRetried(url, retries - 1);
}

export async function loadCensus(repoRoot: string): Promise<Census> {
  const contract = JSON.parse(await readContract(repoRoot));
  const surface = JSON.parse(readFileSync(join(repoRoot, 'surface.map'), 'utf8'));
  const { sdkMethods, errors, localHelpers, localParams, reservedCodes, policy } = contract;
  if (!sdkMethods?.length || !errors?.length || !localHelpers || !localParams || !reservedCodes || !policy?.apiCodes || !policy.sdkErrors) {
    throw new Error('extractor: contract.json lacks a part of the census');
  }
  const apiCodes: Record<string, number> = { ...policy.apiCodes, ...reservedCodes };
  return {
    methods: sdkMethods,
    routeErrors: errors,
    localHelpers,
    localParams,
    apiCodes,
    sdkCodes: Object.keys(policy.sdkErrors).filter((code) => !(code in apiCodes)),
    types: surface.types,
    optionsParams: surface.params,
  };
}

// One spelling of a name across the contract and Rust: `pdfStream`, `pdf_stream`.
export function foldName(name: string): string {
  return name.toLowerCase().replace(/[^a-z0-9]/g, '');
}

export interface ReferenceMethod {
  // The contract's name (`render.pdfStream`), or the function's for a helper
  // of this SDK alone.
  readonly key: string;
  // `render-pdf-stream`: the page's file name.
  readonly slug: string;
  // `client.render.pdf_stream`.
  readonly displayName: string;
  readonly namespace?: string;
  readonly params: readonly ContractParam[];
  readonly item: Item;
}

// Every method of the census, found in the rustdoc JSON, and `render_to_file`,
// which the contract does not list.
export function referenceMethods(td: RustdocCrate, census: Census): ReferenceMethod[] {
  const methods = [...census.methods, ...census.localHelpers.map((method) => ({ method, params: [] }))];
  const found = methods.map(({ method, params }): ReferenceMethod => {
    const [namespace, name] = method.split('.') as [string, string];
    const struct = census.types[namespace]?.[0]?.split(':')[1];
    const rustName = name.replace(/(?<=[a-z0-9])(?=[A-Z])/g, '_').toLowerCase();
    const item = struct ? findMethodOn(td, struct, rustName) : undefined;
    if (!item) throw new Error(`extractor: could not find ${method} in rustdoc JSON`);
    return {
      key: method,
      slug: `${namespace}-${rustName.replace(/_/g, '-')}`,
      displayName: `client.${namespace}.${rustName}`,
      namespace,
      params,
      item,
    };
  });
  const toFile = findTopLevelFunction(td, 'render_to_file');
  if (!toFile) throw new Error('extractor: could not find render_to_file in rustdoc JSON');
  return [
    ...found,
    { key: 'render_to_file', slug: 'render-to-file', displayName: 'render_to_file', params: [], item: toFile },
  ];
}
