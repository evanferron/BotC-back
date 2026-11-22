Feature: Partie complète
    Critère de fin de la phase A : une partie se joue de la création à la fin, sans intervention en base
    après la distribution (seuls les rôles sont fixés pour rendre le scénario déterministe).

    Scenario: Création, nuit, jour, vote, exécution, seconde nuit, fin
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
        And la partie est en "FirstNight"

        # Première nuit, puis premier jour
        When le conteur termine la nuit sans mort
        Then la partie est en "Day"

        # Le village nomme le Démon et l'exécute
        When le conteur enregistre la nomination de "Emilie" par "Alice"
        Then le statut de la réponse est 201
        Given le conteur ouvre le vote
        And "Alice", "Bruno", "Chloe" votent pour
        And "David" vote contre
        And "Emilie" vote contre
        Then le vote est clos avec 3 voix pour
        And "Emilie" est sur l'échafaud
        When le conteur termine le jour
        Then "Emilie" est mort
        And la partie est en "Night"
        And la partie est à la manche 2

        # Seconde nuit avec une mort, puis le conteur déclare la victoire
        When le conteur termine la nuit avec la mort de "Bruno"
        Then la partie est en "Day"
        And "Bruno" est mort
        When le conteur termine la partie : victoire "Good", "Le Démon a été exécuté."
        Then la partie est en "Ended"
        And le camp "Good" a gagné
        When "Alice" consulte le récapitulatif
        Then le récapitulatif révèle le rôle "imp" de "Emilie"
