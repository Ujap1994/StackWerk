/**
 * Project-specific ESLint rules.
 *
 * `no-literal-ui-text`: user-visible text in the React UI must come from the
 * translation files (English and German), never be written into JSX. It
 * reports JSX text that contains letters and string literals in the
 * attributes that screen readers or tooltips show.
 */

/** Attributes whose values are read by people. */
const TEXT_ATTRIBUTES = new Set(['title', 'alt', 'placeholder', 'aria-label', 'aria-description']);

/** @param {string} text */
function hasWords(text) {
  return /\p{L}/u.test(text);
}

/** @type {import('eslint').Rule.RuleModule} */
const noLiteralUiText = {
  meta: {
    type: 'problem',
    docs: { description: 'Disallow user-visible text literals in JSX; use translations.' },
    messages: {
      literal: 'Move "{{text}}" into the translation files (src/shared/i18n) and use t().',
    },
    schema: [],
  },
  create(context) {
    return {
      /** @param {any} node */
      JSXText(node) {
        const text = String(node.value).trim();
        if (hasWords(text)) {
          context.report({ node, messageId: 'literal', data: { text } });
        }
      },
      /** @param {any} node */
      JSXAttribute(node) {
        const name = node.name.type === 'JSXIdentifier' ? node.name.name : '';
        const value = node.value;
        if (
          TEXT_ATTRIBUTES.has(name) &&
          value !== null &&
          value.type === 'Literal' &&
          typeof value.value === 'string' &&
          hasWords(value.value)
        ) {
          context.report({ node: value, messageId: 'literal', data: { text: value.value } });
        }
      },
    };
  },
};

export default {
  meta: { name: 'eslint-plugin-stackwerk' },
  rules: { 'no-literal-ui-text': noLiteralUiText },
};
