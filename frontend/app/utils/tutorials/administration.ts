import type { Tutorial } from './types'

const NO_REGISTRATION = 'Aucune demande d’inscription en attente pour le moment.'
const NO_STATUS = 'Aucun statut n’est créé : ajoutez-en un avec le formulaire du haut.'

export const ADMINISTRATION_TUTORIALS: Tutorial[] = [
  {
    id: 'administration-registrations',
    page: 'administration',
    title: 'Valider une inscription et gérer les comptes',
    description:
      'Accepter ou refuser une demande, puis désactiver, réactiver ou supprimer un compte.',
    icon: 'lucide:user-round-plus',
    steps: [
      {
        route: '/administration#registrations',
        target: 'admin-tab-registrations',
        title: 'Les demandes d’inscription',
        text: [
          'Une personne se connecte avec Discord puis renseigne son **prénom** et son **nom** : son compte arrive ici, **en attente**, et ne peut rien ouvrir tant qu’il n’est pas validé.',
          'Toute la **page Administration** demande la page **Administration** cochée dans un rôle, ou les droits **super-admin**.',
        ],
      },
      {
        route: '/administration#registrations',
        target: 'admin-registration',
        title: 'Une demande',
        text: [
          'Le **prénom** et le **nom** donnés à l’inscription, le compte **Discord** et, s’il est connu, le **téléphone**.',
        ],
        missing: NO_REGISTRATION,
      },
      {
        route: '/administration#registrations',
        target: 'admin-registration-approve',
        title: 'Valider',
        text: [
          '**Valider** active le compte, sans confirmation : il ouvre aussitôt les pages communes (**Dispatch**, **Hôpital**, **Crise**, **Agenda**, **Documents**, **Stock**, **Pôles & Spé**).',
          'Les autres pages viennent d’un rôle (onglet **Rôles**) ou d’un droit de formation.',
        ],
        missing: NO_REGISTRATION,
      },
      {
        route: '/administration#registrations',
        target: 'admin-registration-reject',
        title: 'Refuser',
        text: [
          '**Refuser** passe le compte en **Refusé**, sans confirmation. Il pourra encore être activé plus tard dans l’onglet **Comptes**.',
        ],
        missing: NO_REGISTRATION,
      },
      {
        route: '/ressources-humaines',
        target: 'hr-employee-edit',
        requires: 'human-resources',
        title: 'Lier sa tuile',
        text: [
          'Une fois le compte validé, liez-le à la fiche de l’employé : **crayon** de la fiche, champ **Compte associé**.',
        ],
        missing: 'Aucun employé n’est affiché pour le moment.',
      },
      {
        route: '/administration#users',
        target: 'admin-user-badges',
        title: 'Les comptes',
        text: [
          'Chaque compte avec son statut (**Actif**, **En attente**, **Désactivé**, **Refusé**) et ses badges : **Direction**, **Dev**, **Staff 21**, **Super-admin** (**bouclier barré** s’il a coupé ses droits).',
        ],
      },
      {
        route: '/administration#users',
        target: 'admin-user-activation',
        title: 'Désactiver, réactiver, supprimer',
        text: [
          '**Désactiver** coupe l’accès du compte, **Activer** le lui rend. **Supprimer**, après confirmation, efface le compte et **garde sa tuile**, sans compte lié.',
          'Ni votre propre compte, ni le **dernier administrateur actif** ne peuvent être désactivés ou supprimés.',
        ],
      },
    ],
  },
  {
    id: 'administration-roles',
    page: 'administration',
    title: 'Créer un rôle et le donner à un compte',
    description: 'Ce qu’un rôle ouvre, comment le créer, le modifier et l’attribuer.',
    icon: 'lucide:user-round-cog',
    steps: [
      {
        route: '/administration#roles',
        target: 'admin-role-create',
        title: 'Un rôle',
        text: [
          'Un rôle ouvre des **pages** et donne des **permissions**. Un compte peut avoir plusieurs rôles : il **cumule** ce que chacun donne.',
          '**Ajouter un rôle** ouvre une fenêtre : donnez-lui un **nom** (unique), cochez ce qu’il ouvre, puis **Créer le rôle**.',
        ],
      },
      {
        route: '/administration#roles',
        target: 'admin-role-card',
        title: 'Les pages accessibles',
        text: [
          'Seules **Direction** et **Administration** se cochent : les autres pages sont ouvertes à tout compte validé.',
          '**Ressources humaines** suit le droit « **Ressources humaines** » et **Formation** le droit **Formateur**, donnés par les formations de **Pôles & Spé**.',
        ],
      },
      {
        route: '/administration#roles',
        target: 'admin-role-card',
        title: 'Les permissions',
        text: [
          '**Gérer l’hôpital** : créer, renommer et supprimer les chambres et les lits de l’**Hôpital**, et les formations de **Pôles & Spé**. La **Direction** l’a déjà par son grade.',
          '**Prendre en charge les blessés** : seule permission qui se coche aussi sur un rôle **Spectateur** (voir l’étape suivante).',
        ],
        missing:
          'Vous avez « **Gérer l’hôpital** » par un de vos rôles : cette permission ne se donne pas depuis votre compte (seul un super-admin, ou un administrateur qui ne l’a pas, le peut).',
      },
      {
        route: '/administration#roles',
        target: 'admin-role-card',
        title: 'Un rôle Spectateur',
        text: [
          'Coché, le rôle devient **Spectateur** : le compte ne voit que le **Dispatch**, l’**Hôpital** et la **Crise**, sans rien pouvoir modifier. Ce type **l’emporte** sur les autres rôles du compte.',
          'Pour qu’il aide aux soins, cochez en plus **Prendre en charge les blessés** : il peut alors remplir les lignes des blessés en **Crise** (**canal**, **chambre**, **identité**, **blessures**, **médecins**, **Arrivé**, **Soigné**) et affecter, modifier ou libérer un patient dans un lit de l’**Hôpital**. Il ne peut toujours pas ajouter ni supprimer de blessé, ni lancer la **Tempête**.',
        ],
      },
      {
        route: '/administration#roles',
        target: 'admin-role-card',
        title: 'Modifier un rôle',
        text: [
          'Cliquez sur un rôle pour le **déplier** : renommez-le, changez ses **pages** et ses **permissions**, puis **Enregistrer les changements**. **Supprimer le rôle** est en bas.',
          'Retirer la page **Administration** à son **dernier administrateur actif**, en modifiant ou en supprimant un rôle, est refusé.',
        ],
        missing: 'Aucun rôle n’est créé : ajoutez-en un avec « **Ajouter un rôle** ».',
      },
      {
        route: '/administration#users',
        target: 'admin-user-roles',
        title: 'Donner le rôle à un compte',
        text: [
          'Dans l’onglet **Comptes**, ouvrez la **liste des rôles** du compte et cochez ou décochez : c’est **enregistré aussitôt**.',
        ],
      },
      {
        route: '/administration#roles',
        title: 'Si vous avez « Gérer l’hôpital »',
        text: [
          'Un compte qui tient « **Gérer l’hôpital** » d’un de ses rôles (hors super-admin) ne peut ni donner ni retirer cette permission ou la page **Direction** à un rôle, ni supprimer un rôle qui les donne.',
          'Il ne peut pas non plus donner ou retirer un rôle qui ouvre la page **Direction**, ni changer ses **propres rôles**.',
        ],
      },
    ],
  },
  {
    id: 'administration-statuses',
    page: 'administration',
    title: 'Les statuts d’intervention',
    description:
      'Les choix proposés sur les interventions du Dispatch : les créer, les ranger et l’ordre des cartes.',
    icon: 'lucide:list-checks',
    steps: [
      {
        route: '/administration#statuses',
        target: 'admin-status-create',
        title: 'Ajouter un statut',
        text: [
          'Choisissez le **type**, un **emoji**, un **libellé** (obligatoire), une **couleur** si l’intervention doit être teintée, et cochez **Primo Inter** pour lier l’intervention à la **page Crise**.',
        ],
      },
      {
        route: '/administration#statuses',
        target: 'admin-status-create',
        title: 'Les types',
        text: [
          '**Statut** (**Patrouille**, **Inter**…), **Rendez-vous**, **Formation**, **Consultation** ou **Lieu** : ils donnent leur titre aux cartes (**Inter.**, **RDV.**, **Forma.**, **Consult.**). Un lieu compte comme une **Inter**.',
          'Une consultation remplace le **ZIP** par une **salle** : les chambres et lits cochés « **Lieu de consultation** » dans l’**Hôpital**.',
        ],
      },
      {
        route: '/administration#statuses',
        target: 'admin-status-row',
        title: 'Modifier un statut',
        text: [
          'Cliquez sur l’**emoji** ou le **libellé** pour le modifier, sur la **pastille ronde** pour la **couleur**, ou sur **Primo**. Une ligne modifiée **passe en vert** : **✓** enregistre, **↶** annule.',
          'Changer le **type** s’enregistre tout de suite et range l’entrée **à la fin** de son nouveau type.',
        ],
        missing: NO_STATUS,
      },
      {
        route: '/administration#statuses',
        target: 'admin-status-position',
        title: 'L’ordre dans le menu',
        text: [
          'Les statuts sont proposés dans cet ordre sur le **Dispatch**. Glissez la ligne par sa **poignée**, ou tapez sa **position** : c’est **enregistré aussitôt**.',
        ],
        missing: NO_STATUS,
      },
      {
        route: '/administration#statuses',
        target: 'admin-status-delete',
        title: 'Supprimer',
        text: [
          'La **corbeille** au bout de la ligne : elle apparaît **au survol** de la ligne (toujours affichée sur téléphone).',
          'Après confirmation. C’est refusé tant qu’une intervention du **Dispatch** a ce statut : changez-le d’abord sur la carte.',
        ],
        missing: NO_STATUS,
      },
      {
        route: '/administration#statuses',
        target: 'admin-card-order',
        title: 'L’ordre des cartes',
        text: [
          'Dépliez ce bloc pour ranger les catégories de cartes du **Dispatch** (**Interventions**, **Rendez-vous**…) avec les **flèches**. Les cartes sont **numérotées** dans chaque catégorie.',
          'Le changement s’applique tout de suite sur le **Dispatch**.',
        ],
      },
    ],
  },
  {
    id: 'administration-settings',
    page: 'administration',
    title: 'Les paramètres généraux',
    description:
      'Le nom et les images du site, les alertes d’astreinte, la Tempête automatique et Google Sheets.',
    icon: 'lucide:settings-2',
    steps: [
      {
        route: '/administration#settings',
        target: 'admin-branding',
        title: 'Nom, logo et image de fond',
        text: [
          'Le **nom du site** (32 caractères, vide il redevient « **BCES** »), le **logo** et l’**image de fond** de la page de connexion.',
          'Images en PNG, JPEG ou WebP, réduites si elles sont trop lourdes. **Par défaut** remet l’image d’origine. Tout s’applique aussitôt, sur toutes les pages.',
        ],
      },
      {
        route: '/administration#settings',
        target: 'admin-astreinte',
        title: 'Les alertes d’astreinte',
        text: [
          'Le badge d’un agent **passe au rouge** s’il reste trop longtemps en **astreinte**. Trois cas, chacun avec son délai en minutes et sa case **Activer**.',
          'N’oubliez pas **Enregistrer** en bas du bloc.',
        ],
      },
      {
        route: '/administration#settings',
        target: 'admin-storm',
        title: 'La Tempête automatique',
        text: [
          'Remet le **Dispatch** à zéro chaque jour à l’**heure** choisie : affectations retirées, radios éteintes, hôpital fermé. Les interventions sont **gardées**.',
          'Cochez, choisissez l’**heure**, puis **Enregistrer** : la prochaine **Tempête** s’affiche en bas.',
        ],
      },
      {
        route: '/administration#settings',
        target: 'admin-google-account',
        title: 'Le compte de service Google',
        text: [
          'Déposez le **fichier JSON** du **compte de service Google** (ou **Parcourir les fichiers**) : l’import démarre aussitôt. Le fichier est chiffré et stocké sur le S3, jamais envoyé au navigateur.',
          'Il sert aux trois liaisons qui suivent.',
        ],
      },
      {
        route: '/administration#settings',
        target: 'admin-google-write',
        title: 'L’écriture du Dispatch',
        text: [
          'L’**ID du Google Sheets**, le **nom de l’onglet** et les **cellules** où écrire le nom et le téléphone de la **Centrale**, le **statut de l’hôpital** et une information.',
          'Un **message personnalisé** passe avant le **modèle automatique par grade**. Activez la **synchronisation**, puis **Enregistrer l’écriture**.',
        ],
      },
      {
        route: '/administration#settings',
        target: 'admin-google-read',
        title: 'La lecture des disponibilités',
        text: [
          'La feuille d’où le **Dispatch** lit les statuts **LSES** et **SAFD** : son **ID**, son **onglet** et les deux **cellules** à lire. Cochez l’**activation**, puis enregistrez.',
        ],
      },
      {
        route: '/administration#settings',
        target: 'admin-blood-sheet',
        title: 'Les poches de sang',
        text: [
          'Recopie le stock de poches de sang dans une feuille, après chaque modification du stock et à minuit.',
          'Renseignez la feuille et les **cellules**, activez l’**envoi**. **Envoyer maintenant** réécrit la feuille tout de suite.',
        ],
      },
    ],
  },
]
