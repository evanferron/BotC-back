Feature: Grimoire et corrections du conteur
    Le conteur voit l'état complet de chaque joueur et le corrige à tout moment de la partie.

    Background:
        Given la base de données est réinitialisée
        And les comptes "Conteur", "Alice", "Bruno", "Chloe", "David", "Emilie" existent
        And "Conteur" a créé une partie de 5 joueurs
        And "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "chef"
        And "Bruno" a le rôle "monk"
        And "Chloe" a le rôle "soldier"
        And "David" a le rôle "poisoner"
        And "Emilie" a le rôle "imp"


    # ============================================================================
    # Lecture
    # ============================================================================

    Scenario: Le conteur lit le grimoire
        When le conteur consulte le grimoire
        Then le statut de la réponse est 200
        And la réponse contient 5 joueurs
        And le grimoire donne le rôle "imp" à "Emilie"

    Scenario: Un joueur ne lit pas le grimoire
        When "Alice" consulte le grimoire
        Then le statut de la réponse est 403


    # ============================================================================
    # Corrections
    # ============================================================================

    Scenario: Le conteur tue puis ressuscite un joueur
        When le conteur corrige "Alice" avec:
            | is_alive | false |
        Then le statut de la réponse est 200
        And "Alice" est mort
        When le conteur corrige "Alice" avec:
            | is_alive | true |
        Then "Alice" est vivant

    Scenario: Le conteur rend un vote fantôme
        Given le conteur termine la nuit avec la mort de "Alice"
        When le conteur corrige "Alice" avec:
            | has_ghost_vote | false |
        Then "Alice" n'a plus de vote fantôme
        When le conteur corrige "Alice" avec:
            | has_ghost_vote | true |
        Then "Alice" a encore son vote fantôme

    Scenario: Le joueur voit son nouveau rôle
        When le conteur corrige "David" avec:
            | role_id   | imp  |
            | alignment | Evil |
        Then le statut de la réponse est 200
        And "David" voit le rôle "imp"
        And le grimoire donne le rôle "imp" à "David"

    Scenario: Le rôle affiché remplace ce que voit le joueur, puis s'efface
        When le conteur corrige "Alice" avec:
            | shown_role_id | monk |
        Then "Alice" voit le rôle "monk"
        When le conteur efface le rôle affiché de "Alice"
        Then "Alice" voit le rôle "chef"

    Scenario: Un rôle hors du script est refusé
        When le conteur corrige "Alice" avec:
            | role_id | inconnu |
        Then le statut de la réponse est 400
        And la réponse contient:
            | code | BAD_REQUEST |

    Scenario: Un joueur ne corrige personne
        When "Alice" corrige "Bruno" avec:
            | is_alive | false |
        Then le statut de la réponse est 403

    Scenario: Une note trop longue est refusée
        When le conteur écrit une note de 501 caractères pour "Alice"
        Then le statut de la réponse est 422


    # ============================================================================
    # Rôle de façade
    # ============================================================================

    Scenario: L'Espion qui passe pour un Villageois est exécuté par la Vierge
        Given "Bruno" a le rôle "virgin"
        And "David" a le rôle "spy"
        And le conteur corrige "David" avec:
            | registered_role_id | chef |
        And le conteur termine la nuit sans mort
        When le conteur enregistre la nomination de "Bruno" par "David"
        Then la Vierge a exécuté "David"
        And "David" est mort
        And la partie est en "Night"

    Scenario: L'Espion sans façade ne déclenche pas la Vierge
        Given "Bruno" a le rôle "virgin"
        And "David" a le rôle "spy"
        And le conteur termine la nuit sans mort
        When le conteur enregistre la nomination de "Bruno" par "David"
        Then "David" est vivant
        And la partie est en "Council"


    # ============================================================================
    # Ordre de la table
    # ============================================================================

    Scenario: Le conteur reproduit l'ordre réel de la table
        When le conteur place la table dans l'ordre "Emilie", "Chloe", "Alice", "David", "Bruno"
        Then le statut de la réponse est 200
        And la table est dans l'ordre "Emilie", "Chloe", "Alice", "David", "Bruno"

    Scenario: Le grimoire suit l'ordre de la table
        Given le conteur place la table dans l'ordre "Bruno", "Alice", "Emilie", "Chloe", "David"
        Then le grimoire est dans l'ordre "Bruno", "Alice", "Emilie", "Chloe", "David"

    Scenario: Un joueur ne réordonne pas la table
        When Alice place la table dans l'ordre "Bruno", "Alice", "Emilie", "Chloe", "David"
        Then le statut de la réponse est 403

    Scenario: Il manque un joueur
        When le conteur place la table dans l'ordre "Bruno", "Alice", "Emilie", "Chloe"
        Then le statut de la réponse est 422
        And la table est dans l'ordre "Alice", "Bruno", "Chloe", "David", "Emilie"

    Scenario: Un joueur apparaît deux fois
        When le conteur place la table dans l'ordre "Bruno", "Alice", "Emilie", "Chloe", "Chloe"
        Then le statut de la réponse est 422

    Scenario: La table est figée une fois la partie terminée
        Given le conteur termine la partie : victoire "Good"
        When le conteur place la table dans l'ordre "Bruno", "Alice", "Emilie", "Chloe", "David"
        Then le statut de la réponse est 409


    # ============================================================================
    # Statuts du conteur
    # ============================================================================

    Scenario: Le conteur pose puis retire des statuts
        When le conteur pose les statuts "Poisoned, Protected" sur "Alice"
        Then le statut de la réponse est 200
        And le grimoire donne les statuts "Poisoned, Protected" à "Alice"
        When le conteur pose les statuts "Protected" sur "Alice"
        Then le grimoire donne les statuts "Protected" à "Alice"
        When le conteur pose les statuts "" sur "Alice"
        Then le grimoire donne les statuts "" à "Alice"

    Scenario: Les statuts restent secrets
        Given le conteur pose les statuts "Poisoned" sur "Alice"
        Then aucun joueur n'expose de statut

    Scenario: Le poison et la protection tombent à la nuit suivante
        Given le conteur pose les statuts "Poisoned, Protected, RedHerring, Marked" sur "Alice"
        And le conteur termine la nuit sans mort
        When le conteur termine le jour
        Then le grimoire donne les statuts "RedHerring, Marked" à "Alice"

    Scenario: Un statut inconnu est refusé
        When le conteur pose les statuts "Cursed" sur "Alice"
        Then le statut de la réponse est 422
