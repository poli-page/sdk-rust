/*
 * Wraps a site's Starlight config with the poli-page docs theme:
 *
 *     starlight(withTheme(polipagePreset({ profile: 'integration', framework: 'Gin', repo: 'poli-page/gin' })))
 *
 * `@preset/theme/…` is the folder this file sits in, as the site's config aliases it.
 * Every key it does not name passes through.
 */
import { readFileSync } from 'node:fs';

const themeFile = (name) => new URL(name, import.meta.url);

export function withTheme(config) {
	const themes = JSON.parse(readFileSync(themeFile('ec-themes.json'), 'utf8'));
	const poliGrammar = JSON.parse(readFileSync(themeFile('poli-grammar.json'), 'utf8'));
	const { shiki } = config.expressiveCode ?? {};
	return {
		...config,
		// The preset's own indigo `styles/poli-page.css` drops out.
		customCss: ['@preset/theme/poli-page.css'],
		// The roles carry the design system's contrast: keep their exact colours, as the docs site does.
		expressiveCode: {
			...config.expressiveCode,
			themes,
			minSyntaxHighlightingColorContrast: 0,
			// The `{{ }}` and `@for` scopes of the Poli syntax, which the themes already colour.
			shiki: { ...shiki, langs: [...(shiki?.langs ?? []), poliGrammar] },
		},
		components: {
			...config.components,
			Header: '@preset/theme/Header.astro',
		},
	};
}
