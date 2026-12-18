import type { Tutorial } from './types'

/** Texte des étapes dont l'élément n'apparaît qu'avec le droit Stock. */
const STOCK_RIGHT =
  'Réservé au droit **Stock** : il faut avoir validé une formation de **Pôles & Spé** qui donne ce droit (ou y être « **En cours** »). Les super-admins l’ont aussi.'

export const STOCK_TUTORIALS: Tutorial[] = [
  {
    id: 'stock-inventory',
    page: 'stock',
    title: 'Mettre à jour un emplacement',
    description:
      'Compter le frigo ou les placards, saisir le stock actuel et noter l’inventaire.',
    icon: 'lucide:clipboard-check',
    steps: [
      {
        route: '/stock#frigo',
        target: 'stock-tabs',
        title: 'Les emplacements',
        text: [
          'Le stock est rangé par emplacement : **Frigo**, **Placards** et **Poches de sang**. L’onglet **Commandes** regroupe ce qu’il faut acheter aux entreprises.',
          'Le **résumé** du haut compte les articles, ceux à commander, le prix estimé de la commande, les poches utilisables et les commandes en attente.',
        ],
      },
      {
        route: '/stock#frigo',
        target: 'stock-meters',
        title: 'L’état de l’emplacement',
        text: [
          'Le **poids stocké** se compare à la capacité de l’emplacement, et la **place restante** dit si toute la commande rentrera.',
          '**Dernière mise à jour** : qui a compté et quand. Au-delà de 24 h, l’inventaire est à refaire et une **pastille** apparaît sur **Stock** dans le menu.',
          'La **capacité** se modifie avec le droit **Stock**.',
        ],
      },
      {
        route: '/stock#frigo',
        target: 'stock-current',
        title: 'Saisir le stock compté',
        text: [
          'Dans **Stock actuel**, tapez le nombre compté, ou **+10** / **-5** pour ajouter ou retirer.',
          '**Entrée** enregistre et passe à la ligne suivante (**Maj + Entrée** ou **↑** pour remonter, **Échap** pour annuler). Tout le monde peut mettre le stock à jour.',
          'Une ligne passe en **rouge** quand l’article est à **0** et que son **stock de base** est aussi à 0 : plus rien en réserve, et rien de prévu à commander.',
        ],
        missing:
          'Aucun article dans cet emplacement pour l’instant : il faut le droit **Stock** pour en ajouter.',
      },
      {
        route: '/stock#frigo',
        target: 'stock-order-column',
        title: 'Ce qu’il faut commander',
        text: [
          '**À commander** est l’écart entre le **stock de base** et le **stock actuel**, arrondi à la dizaine. Un article en **rupture** chez le fournisseur n’est pas proposé.',
          'Le **prix** et le **poids** de la commande suivent, prix de gros et prix du jour compris.',
        ],
        missing: 'Aucun article dans cet emplacement pour l’instant.',
      },
      {
        route: '/stock#placard',
        target: 'stock-search',
        title: 'Retrouver un article',
        text: [
          'Cherchez un article par son nom, **filtrez par entreprise**, ou n’affichez que ceux à commander avec le bouton **À commander**.',
        ],
      },
      {
        route: '/stock#placard',
        target: 'stock-mark-updated',
        title: 'Inventaire fait',
        text: [
          'Saisir un stock note déjà l’heure de la mise à jour. Si tout est juste et que rien n’a changé, **Inventaire fait** la note quand même.',
        ],
      },
    ],
  },
  {
    id: 'stock-items',
    page: 'stock',
    title: 'Gérer les articles',
    description:
      'Ajouter et ranger les articles, les entreprises qui les vendent et les prix de gros (droit Stock).',
    icon: 'lucide:package',
    steps: [
      {
        route: '/poles-specialites',
        target: 'training-right',
        title: 'Le droit Stock',
        text: [
          'Gérer les articles, les entreprises, les commandes et la destruction des poches est réservé au droit **Stock**.',
          'Il vient d’une formation de **Pôles & Spé** qui donne le droit « **Stock** » : ceux qui l’ont validée, ou y sont « **En cours** », l’ont. Sans ce droit, on met seulement le stock à jour.',
        ],
        missing:
          'Aucune formation de **Pôles & Spé** ne donne de droit pour le moment : la **Direction** ou un rôle « **Gérer l’hôpital** » peut en régler une.',
      },
      {
        route: '/stock#placard',
        target: 'stock-add-item',
        title: 'Ajouter un article',
        text: [
          'Renseignez le **nom** (et son emoji, repris dans le récapitulatif Discord), l’**emplacement**, le lien de l’**image**, le **stock de base**, le **prix** et le **poids** à l’unité.',
          'Cochez les **entreprises qui le vendent** : il apparaîtra dans leurs commandes. « **Rupture de stock** » le retire des commandes.',
        ],
        missing: STOCK_RIGHT,
      },
      {
        route: '/stock#placard',
        target: 'stock-item-actions',
        title: 'Modifier ou supprimer',
        text: [
          'Le **crayon** ouvre la fiche de l’article, la **corbeille** le supprime du stock.',
        ],
        missing: `Aucun article à modifier ici, ou pas le droit nécessaire. ${STOCK_RIGHT}`,
      },
      {
        route: '/stock#placard',
        target: 'stock-blood-item',
        title: 'Perfusion sanguine',
        text: [
          'Cet article est épinglé en haut des **Placards**, en **lecture seule** : son stock est le total des **poches de sang** et son prix celui de l’**entreprise de destruction**.',
          'Avec le droit **Stock**, on n’y change que l’**emoji**, l’**image**, le **poids** et le **stock de base**.',
        ],
        missing: 'L’article **Perfusion sanguine** n’est pas affiché.',
      },
      {
        route: '/stock#placard',
        target: 'stock-sort',
        title: 'L’ordre des articles',
        text: [
          '**Glissez les lignes**, ou utilisez les **flèches**, pour changer l’ordre (sans filtre actif). **Trier A → Z** remet l’emplacement dans l’ordre alphabétique.',
        ],
        missing: STOCK_RIGHT,
      },
      {
        route: '/stock#placard',
        target: 'stock-companies',
        title: 'Les entreprises',
        text: [
          'Chaque entreprise a un **nom**, un **logo** et la case **Commandable** : décochée, on suit ses articles sans la proposer dans les commandes.',
          'Supprimer une entreprise **garde ses articles** en stock et l’historique des commandes.',
        ],
        missing: STOCK_RIGHT,
      },
      {
        route: '/stock#placard',
        target: 'stock-price-groups',
        title: 'Les prix de gros',
        text: [
          'Un **groupe** a un **seuil** : quand la quantité commandée de tous ses articles le dépasse, chacun passe à son **prix de gros**.',
          'Le **groupe**, le **prix de gros** et un éventuel **prix réduit certains jours** se règlent dans la fiche de l’article. Le **prix le plus bas** l’emporte.',
        ],
        missing: STOCK_RIGHT,
      },
    ],
  },
  {
    id: 'stock-blood',
    page: 'stock',
    title: 'Les poches de sang',
    description:
      'Compter les poches par date de péremption, recaler la liste et suivre les périmées.',
    icon: 'lucide:droplet',
    steps: [
      {
        route: '/stock#sang',
        target: 'stock-blood-list',
        title: 'Une ligne par date de péremption',
        text: [
          'La liste couvre **30 jours** à partir de sa date de départ. Les poches **périmées** restent affichées en haut jusqu’à leur destruction, les autres sont **à venir**.',
          '« **Masquer les 0** » cache les jours périmés sans poche.',
        ],
      },
      {
        route: '/stock#sang',
        target: 'stock-blood-day',
        title: 'Saisir les poches',
        text: [
          'Tapez le nombre de poches qui périment ce jour-là, ou **+5** / **-2**. **Entrée** enregistre et passe à la ligne suivante.',
          'Tout le monde peut compter les poches. **Inventaire fait** note l’heure si rien n’a changé.',
        ],
        missing: 'Aucun jour n’est affiché dans la liste.',
      },
      {
        route: '/stock#sang',
        target: 'stock-blood-recal',
        title: 'Recaler les dates',
        text: [
          'Choisissez la nouvelle **date de départ** de la liste : les poches restent sur leur vraie date de péremption.',
          'Sans le droit **Stock**, on ne peut pas recaler après des poches encore en stock.',
        ],
      },
      {
        route: '/stock#sang',
        target: 'stock-blood-stats',
        title: 'Le bilan',
        text: [
          '**Utilisables** (dont celles à utiliser aujourd’hui), **périmées** (avec le coût de leur destruction), et **dons au LSES** : le surplus au-delà d’un seuil de poches utilisables.',
          'Le **seuil** des dons se modifie avec le droit **Stock**.',
        ],
      },
      {
        route: '/stock#sang',
        target: 'stock-blood-destroyer',
        title: 'La destruction des périmées',
        text: [
          'L’**entreprise de destruction** et son **prix par poche** se choisissent avec le droit **Stock**.',
          'La destruction se fait en joignant les poches périmées à une commande à cette entreprise, dans l’onglet **Commandes** : les plus anciennes **sortent alors du stock**.',
        ],
      },
    ],
  },
  {
    id: 'stock-orders',
    page: 'stock',
    title: 'Passer et suivre une commande',
    description:
      'Voir ce qu’il faut acheter à chaque entreprise, passer la commande et suivre sa livraison.',
    icon: 'lucide:shopping-cart',
    steps: [
      {
        route: '/stock#commandes',
        target: 'stock-company-card',
        title: 'À commander par entreprise',
        text: [
          'Une carte par entreprise commandable : le nombre d’articles à commander, le prix et le poids, et pour l’entreprise de destruction les poches périmées à détruire.',
        ],
        missing:
          'Aucune entreprise commandable : avec le droit **Stock**, ajoutez des entreprises puis liez-les aux articles.',
      },
      {
        route: '/stock#commandes',
        target: 'stock-new-order',
        title: 'Passer une commande',
        text: [
          '**Nouvelle commande** (ou « **Commander** » sur une carte) : choisissez l’entreprise, ses articles arrivent avec la quantité à commander, à ajuster (un nombre, ou **+10** / **-5**).',
          'Chez l’entreprise de destruction, joignez la **destruction des poches périmées**. La commande s’ajoute à l’historique, « **En attente** ».',
        ],
        missing: `Les commandes sont réservées au droit **Stock** : sans lui, on consulte seulement ce qu’il faut commander et l’historique. ${STOCK_RIGHT}`,
      },
      {
        route: '/stock#commandes',
        target: 'stock-order-row',
        title: 'L’historique',
        text: [
          'Chaque commande montre l’entreprise, la date, qui l’a passée, le nombre d’articles, le prix et le poids. La **flèche** ouvre son détail.',
          'Filtrez l’historique par **entreprise** ou par **statut**.',
        ],
        missing: 'Aucune commande pour l’instant.',
      },
      {
        route: '/stock#commandes',
        target: 'stock-order-status',
        title: 'Le statut',
        text: [
          '**En attente**, **Livré** ou **Inconnu** : avec le droit **Stock**, changez-le quand la commande arrive.',
          'Le statut **ne touche pas au stock** : une fois la commande **Livrée**, mettez le stock à jour avec le bouton suivant.',
        ],
        missing: 'Aucune commande pour l’instant.',
      },
      {
        route: '/stock#commandes',
        target: 'stock-order-apply',
        title: 'Mettre à jour le stock',
        text: [
          'Sur une commande **Livrée**, ce bouton ouvre le détail de ce qui change : les articles reçus s’ajoutent au **stock actuel**, les poches périmées détruites sont retirées.',
          'Il ne sert **qu’une fois** par commande : l’icône cochée indique ensuite qui l’a fait. Le bouton est grisé tant que la commande n’est pas livrée, ou sans le droit **Stock**.',
        ],
        missing: 'Aucune commande pour l’instant.',
      },
      {
        route: '/stock#commandes',
        target: 'stock-order-copy',
        title: 'Le récapitulatif Discord',
        text: [
          'Ce bouton **copie le récapitulatif** de la commande, prêt à coller sur Discord.',
        ],
        missing: 'Aucune commande pour l’instant.',
      },
    ],
  },
]
