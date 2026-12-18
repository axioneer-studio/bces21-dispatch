<script setup lang="ts">
import ShareDialog from '~/components/ShareDialog.vue'
import type { DispatchLink } from '~/composables/useDispatchStore'
import { linkHost } from '~/utils/links'

/** Liens importants du Dispatch, gérés dans Administration › Liens. */
const visible = defineModel<boolean>('visible', { required: true })
defineProps<{ links: DispatchLink[] }>()
</script>

<template>
  <ShareDialog
    v-model:visible="visible"
    title="Liens importants"
    icon="lucide:globe"
    tone="info"
    cancel-label="Fermer"
    hide-confirm
  >
    <template #content>
      <ul v-if="links.length" class="lk">
        <li v-for="link in links" :key="link.id">
          <a
            :href="link.url"
            target="_blank"
            rel="noopener noreferrer"
            :title="link.url"
            class="lk__link"
            @click="visible = false"
          >
            <SiteLogo :src="link.logo_url" :light-src="link.logo_light_url" />
            <span class="lk__text">
              <strong>{{ link.title }}</strong>
              <small>{{ linkHost(link.url) }}</small>
            </span>
            <Icon name="lucide:external-link" size="14" class="lk__out" />
          </a>
        </li>
      </ul>
      <p v-else class="lk__empty">
        Aucun lien. Ils s’ajoutent dans Administration › Liens.
      </p>
    </template>
  </ShareDialog>
</template>

<style scoped>
.lk {
  display: grid;
  margin: 0;
  padding: 0;
  overflow: hidden;
  border: 1px solid var(--dp-line);
  border-radius: 11px;
  list-style: none;
}

.lk li + li {
  border-top: 1px solid var(--dp-line);
}

.lk__link {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  color: var(--dp-text);
  background: var(--dp-panel-2);
  text-decoration: none;
  transition: background 0.12s ease;
}

.lk__link:hover,
.lk__link:focus-visible {
  background: var(--dp-info-soft);
  outline: 0;
}

.lk__text {
  display: grid;
  flex: 1;
  min-width: 0;
  gap: 2px;
}

.lk__text > * {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.lk__text strong {
  font-size: 13px;
  font-weight: 650;
}

.lk__text small {
  color: var(--dp-text-2);
  font-size: 11px;
}

.lk__out {
  flex-shrink: 0;
  color: var(--dp-text-dim);
}

.lk__link:hover .lk__out {
  color: var(--dp-info);
}

.lk__empty {
  margin: 0;
  color: var(--dp-text-2);
  font-size: 12px;
  text-align: center;
}
</style>
