// @ts-check
import withNuxt from './.nuxt/eslint.config.mjs'

export default withNuxt({
  rules: {
    // Prettier gère la mise en forme : il écrit `<input />`, que cette règle refuse.
    'vue/html-self-closing': 'off',
    // `delete state[id]` est la façon de retirer une clé d'un objet réactif
    // servant de dictionnaire (Vue suit la suppression).
    '@typescript-eslint/no-dynamic-delete': 'off',
    // Ces composants ont une prop nommée `slot` (le créneau du Dispatch),
    // pas l'ancien attribut de slot de Vue 2.
    'vue/no-deprecated-slot-attribute': [
      'error',
      { ignore: ['InterventionCard', 'SlotPanel'] },
    ],
  },
})
