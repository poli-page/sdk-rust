// Build the `_meta.json` sidecar emitted alongside the generated reference
// pages. The shared LangSwitcher component reads sibling SDKs' sidecar files at
// build time to render "this method also exists in: …" affordances.

import type { ReferenceMethod } from './contract.js';

interface MetaSidecar {
  language: 'rust';
  package: { kind: 'crate'; name: string; version: string };
  extractedAt: string;
  extractorVersion: string;
  client: { name: 'PoliPage'; kind: 'struct' };
  methods: ReadonlyArray<{ slug: string; name: string }>;
  errors: ReadonlyArray<{ code: string }>;
}

export function buildMetaSidecar(
  packageVersion: string,
  methods: readonly ReferenceMethod[],
  codes: readonly string[],
): MetaSidecar {
  return {
    language: 'rust',
    package: { kind: 'crate', name: 'poli-page', version: packageVersion },
    extractedAt: new Date().toISOString(),
    extractorVersion: '0.1.0',
    client: { name: 'PoliPage', kind: 'struct' },
    methods: methods.map(({ slug, displayName }) => ({ slug, name: displayName })),
    errors: codes.map((code) => ({ code })),
  };
}
