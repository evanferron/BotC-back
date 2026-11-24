Feature: Journal du conteur et annulation
    Le conteur voit tout ce qui s'est passé, secret compris, et peut annuler sa dernière action.

    Background:
        Given la base de données est réinitialisée
        And les comptes "Conteur", "Alice", "Bruno", "Chloe", "David", "Emilie" existent
        And "Conteur" a créé une partie de 5 joueurs
        And "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie


    Scenario: Le journal montre les choix de la Diseuse et ce qu'elle apprend
        Given le conteur choisit la composition "imp", "poisoner", "fortune_teller", "chef", "empath"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        When le rôle "poisoner" désigne le rôle "chef"
        And le rôle "fortune_teller" désigne les rôles "imp" et "chef"
        Then le journal contient une ligne avec "(Diseuse de bonne aventure) choisit"
        And le journal contient une ligne avec "(Diseuse de bonne aventure) apprend" et "Oui"
        And le journal contient une ligne avec "Empoisonné"
        And le journal contient une ligne avec "(Cuisinier) apprend" et "information fausse"

    Scenario: Un joueur ne lit pas le journal
        Given "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        When "Alice" consulte le journal
        Then le statut de la réponse est 403

    Scenario: Rien à annuler avant la première action du conteur
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        When le conteur annule la dernière action
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | NOTHING_TO_UNDO |

    Scenario: Annuler une correction
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Emilie" a le rôle "imp"
        And le conteur corrige "Alice" avec:
            | is_alive | false |
        Then le journal propose d'annuler "Correction d'un joueur"
        When le conteur annule la dernière action
        Then le statut de la réponse est 200
        And l'action annulée est "Correction d'un joueur"
        And "Alice" est vivant
        And le journal contient une ligne avec "Annulé : Correction d'un joueur"

    Scenario: Annuler la fin du jour ramène le jour et le joueur exécuté
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "monk"
        And "Bruno" a le rôle "soldier"
        And "Chloe" a le rôle "mayor"
        And "David" a le rôle "baron"
        And "Emilie" a le rôle "imp"
        And le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Alice" par "Bruno"
        And le conteur ouvre le vote
        And "Bruno", "Chloe", "David" votent pour
        And le conteur clôt le vote
        And le conteur termine le jour
        And la partie est en "Night"
        When le conteur annule la dernière action
        # Retour juste avant la fin du jour : le conseil était ouvert par la nomination
        Then la partie est en "Council"
        And "Alice" est vivant
        And la partie est à la manche 1

    Scenario: Annuler une victoire automatique
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "monk"
        And "Bruno" a le rôle "soldier"
        And "Chloe" a le rôle "mayor"
        And "David" a le rôle "baron"
        And "Emilie" a le rôle "imp"
        And le conteur termine la nuit sans mort
        And le conteur corrige "Emilie" avec:
            | is_alive | false |
        And la partie est en "Ended"
        When le conteur annule la dernière action
        Then la partie est en "Day"
        And "Emilie" est vivant

    Scenario: Le conteur tue le Démon depuis le grimoire et la partie s'arrête
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "monk"
        And "Bruno" a le rôle "soldier"
        And "Chloe" a le rôle "mayor"
        And "David" a le rôle "baron"
        And "Emilie" a le rôle "imp"
        And le conteur termine la nuit sans mort
        When le conteur corrige "Emilie" avec:
            | is_alive | false |
        Then la partie est en "Ended"
        And le camp "Good" a gagné
