import { defineConfig } from 'astro/config';
import { fileURLToPath } from 'node:url';
import mdx from '@astrojs/mdx';
import starlight from '@astrojs/starlight';
import { unified } from '@astrojs/markdown-remark';

import {
  polipagePreset,
  enforcePageShape,
  canonicalSlugs,
} from './src/preset/index.js';
import { withTheme } from './src/preset/theme/with-theme.js';
import { rehypeInlineCodeBreaks } from './src/preset/theme/inline-code-breaks.js';

// The `@examples` alias is what a page imports the Rust snippets it shows from:
// files of the repo's `examples/`, which `cargo test` compiles and runs.
const examplesRoot = fileURLToPath(new URL('../examples', import.meta.url));

// The preset lives at docs/src/preset/. It's vendored from the
// sdk-docs-preset reference repo; see docs/src/preset/README.md.
// The `@preset` alias is what every MDX file uses to import shared
// components (e.g. `@preset/components/ApiKeyCallout.astro`) and the
// shared CSS path (`@preset/styles/poli-page.css`).
const presetRoot = fileURLToPath(new URL('./src/preset', import.meta.url));

// The SDK profile requires `index.mdx`, but this site has no home page: `/` redirects
// to the Install page (see `redirects` below). The preset is vendored and not edited
// here, so this wrapper lets the lint pass when `index.mdx` is the only violation.
const NO_HOME = /^index\.mdx:0\s+\[required-page\]/;
const canonicalSlugsWithoutHome = (options) => {
  const run = canonicalSlugs(options);
  return (tree, file) => {
    try {
      run(tree, file);
    } catch (error) {
      const violations = String(error.message).split('\n').slice(1).map((line) => line.trim());
      if (violations.length === 0 || !violations.every((line) => NO_HOME.test(line))) throw error;
      file.messages = file.messages.filter((m) => !m.reason.includes('required page missing: index.mdx'));
    }
  };
};

// The page-set lint, with the SDK profile (the default). It goes in both places:
// `markdown.processor` lints `.md` pages, `mdx()` lints `.mdx` pages.
const lint = [enforcePageShape, canonicalSlugsWithoutHome];

// Run `astro build` from this folder (`npm run build` in docs/): the preset
// and the lint read the pages from the working directory.
export default defineConfig({
  site: 'https://poli-page.github.io',
  base: '/sdk-rust',
  // The site has no home page: `/` opens on Install.
  redirects: { '/': '/sdk-rust/getting-started/install/' },
  vite: {
    resolve: {
      alias: { '@preset': presetRoot, '@examples': examplesRoot },
    },
  },
  markdown: {
    processor: unified({ remarkPlugins: lint, rehypePlugins: [rehypeInlineCodeBreaks] }),
  },
  integrations: [
    starlight(
      withTheme(
        polipagePreset({
          language: 'rust',
          repo: 'poli-page/sdk-rust',
          package: { kind: 'crate', name: 'poli-page' },
          minRuntime: '1.93',
        }),
      ),
    ),
    // After starlight(), so Starlight uses this mdx() instead of its own.
    mdx({
      optimize: true,
      gfm: true,
      remarkPlugins: lint,
      rehypePlugins: [rehypeInlineCodeBreaks],
    }),
  ],
});
