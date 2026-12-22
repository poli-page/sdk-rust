/*
 * The inline-code break rules of docs-site spec §12.9.1, as plain functions over hast
 * nodes with no dependency: docs.poli.page runs them in a Sätteri plugin
 * (`integrations/inline-code-breaks.mjs`), the SDK and integration sites in the
 * unified rehype plugin below, so both run one implementation. A site adds it as
 * `rehypePlugins: [rehypeInlineCodeBreaks]` in both `unified({ … })` and `mdx({ … })`.
 */
const SEPARATORS = '/.,_:?&=#}>';

const isSpace = (char) => /\s/.test(char);

/**
 * Splits a chip's text where a line may end: after a separator with a non-space
 * character on both sides (never `.json` at the start or `>` at the end), and after
 * a run of spaces, which `white-space: nowrap` on a segment would otherwise hold.
 * Never after a hyphen: `poli-page-spring-boot-starter` stays whole. The segments
 * join back into `text`.
 */
export function breakSegments(text) {
	const segments = [];
	let start = 0;
	for (let i = 1; i < text.length - 1; i++) {
		const [before, char, after] = [text[i - 1], text[i], text[i + 1]];
		const separator = SEPARATORS.includes(char) && !isSpace(before) && !isSpace(after);
		const endOfSpaces = isSpace(char) && !isSpace(after);
		if (separator || endOfSpaces) {
			segments.push(text.slice(start, i + 1));
			start = i + 1;
		}
	}
	segments.push(text.slice(start));
	return segments;
}

const element = (tagName, properties, children) => ({
	type: 'element',
	tagName,
	properties,
	children,
});

/** Each segment in a `nowrap` span, a `<wbr>` between them: the break is the `<wbr>`'s alone. */
function segmentNodes(segments) {
	return segments.flatMap((segment, i) => {
		const span = element('span', { className: ['nobr'] }, [{ type: 'text', value: segment }]);
		return i === 0 ? [span] : [element('wbr', {}, []), span];
	});
}

/** The children of an inline `code` chip: its text cut at the break points, or whole in a table cell. */
export function chipChildren(chip, inTable) {
	return chip.children.flatMap((child) =>
		child.type === 'text'
			? segmentNodes(inTable ? [child.value] : breakSegments(child.value))
			: [child]
	);
}

/** The empty `div.table-scroll` that scrolls a table wider than the article column. */
export const tableScrollWrapper = () => element('div', { className: ['table-scroll'] }, []);

/**
 * Breaks the chips and wraps the tables below `parent`, which sits in a table cell when `inTable`.
 * Descends into any node with children: `.mdx` pages keep a component's Markdown below an
 * `mdxJsxFlowElement`, which has no `tagName`.
 */
function breakBelow(parent, inTable) {
	parent.children = parent.children.map((child) => {
		if (!child.children) return child;
		if (child.tagName === 'code' && parent.tagName !== 'pre') {
			child.children = chipChildren(child, inTable);
			child.properties = { ...child.properties, dataBreaks: '' };
			return child;
		}
		breakBelow(child, inTable || child.tagName === 'td' || child.tagName === 'th');
		if (child.tagName !== 'table') return child;
		const wrapper = tableScrollWrapper();
		wrapper.children = [child];
		return wrapper;
	});
}

/** Unified rehype plugin: the same chips and table wrappers as docs.poli.page's Sätteri plugin. */
export function rehypeInlineCodeBreaks() {
	return (tree) => breakBelow(tree, false);
}
