// Build the `_meta.json` sidecar emitted alongside the generated reference
// pages. The shared LangSwitcher component reads sibling SDKs' sidecar files at
// build time to render "this method also exists in: …" affordances.

interface MetaSidecar {
  language: 'rust';
  package: { kind: 'crate'; name: string; version: string };
  extractedAt: string;
  extractorVersion: string;
  client: { name: 'PoliPage'; kind: 'struct' };
  methods: ReadonlyArray<{ slug: string; name: string }>;
  errors: ReadonlyArray<{ code: string }>;
}

export function buildMetaSidecar(packageVersion: string): MetaSidecar {
  return {
    language: 'rust',
    package: { kind: 'crate', name: 'poli-page', version: packageVersion },
    extractedAt: new Date().toISOString(),
    extractorVersion: '0.1.0',
    client: { name: 'PoliPage', kind: 'struct' },
    methods: [
      { slug: 'render-pdf', name: 'client.render.pdf' },
      { slug: 'render-pdf-stream', name: 'client.render.pdf_stream' },
      { slug: 'render-document', name: 'client.render.document' },
      { slug: 'documents-get', name: 'client.documents.get' },
      { slug: 'documents-preview', name: 'client.documents.preview' },
      { slug: 'documents-thumbnails', name: 'client.documents.thumbnails' },
      { slug: 'documents-delete', name: 'client.documents.delete' },
      { slug: 'documents-proof', name: 'client.documents.proof' },
      { slug: 'documents-verify', name: 'client.documents.verify' },
      { slug: 'documents-verify-bytes', name: 'client.documents.verify_bytes' },
      { slug: 'documents-verify-file', name: 'client.documents.verify_file' },
      { slug: 'render-to-file', name: 'render_to_file' },
    ],
    errors: [
      { code: 'invalid_options' },
      { code: 'network_error' },
      { code: 'timeout' },
      { code: 'aborted' },
      { code: 'DOWNLOAD_FAILED' },
      { code: 'invalid_response' },
      { code: 'io_error' },
      { code: 'INTERNAL_ERROR' },
      { code: 'MISSING_API_KEY' },
      { code: 'INVALID_API_KEY' },
      { code: 'API_KEY_EXPIRED' },
      { code: 'FORBIDDEN' },
      { code: 'PROJECT_OUT_OF_SCOPE' },
      { code: 'PROJECT_ROLE_REQUIRED' },
      { code: 'PROJECT_ACCESS_REQUIRES_PRO' },
      { code: 'ENVIRONMENT_PROTECTED' },
      { code: 'THUMBNAILS_NOT_AVAILABLE' },
      { code: 'ORGANIZATION_PAYMENT_GRACE' },
      { code: 'ORGANIZATION_CANCELLED' },
      { code: 'ORGANIZATION_PURGED' },
      { code: 'NOT_FOUND' },
      { code: 'PROJECT_NOT_FOUND' },
      { code: 'PROJECT_NOT_IN_ENVIRONMENT' },
      { code: 'TEMPLATE_NOT_FOUND' },
      { code: 'DOCUMENT_NOT_FOUND' },
      { code: 'DOCUMENT_GONE' },
      { code: 'PROOF_NOT_AVAILABLE' },
      { code: 'VALIDATION_ERROR' },
      { code: 'MISSING_DATA' },
      { code: 'MISSING_TEMPLATE_SLUG' },
      { code: 'PROJECT_REQUIRED_FOR_DOCUMENT' },
      { code: 'ENVIRONMENT_MISMATCH' },
      { code: 'TEMPLATE_ERROR' },
      { code: 'TEMPLATE_UNSAFE' },
      { code: 'EMPTY_DOCUMENT' },
      { code: 'RENDER_BODY_TOO_LARGE' },
      { code: 'DOCUMENT_TOO_LARGE' },
      { code: 'QUOTA_EXCEEDED' },
      { code: 'OVERAGE_CAP_EXCEEDED' },
      { code: 'RATE_LIMIT_EXCEEDED' },
      { code: 'STORAGE_ACCESS_DENIED' },
      { code: 'PUBLISH_IN_PROGRESS' },
      { code: 'ORGANIZATION_MIGRATING' },
      { code: 'PROOF_SIGNING_UNAVAILABLE' },
      { code: 'RENDER_TIMEOUT' },
    ],
  };
}
