Feature: Nuit automatique
    Chaque rôle choisit en même temps que les autres ; l'app traite les choix dans l'ordre du script,
    envoie les informations et calcule les morts. Le conteur n'a plus qu'à lever le jour.

    Background:
        Given la base de données est réinitialisée
        And les comptes "Conteur", "Alice", "Bruno", "Chloe", "David", "Emilie" existent
        And "Conteur" a créé une partie de 5 joueurs
        And "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie


    Scenario: Les informations attendent l'Empoisonneur, puis partent seules
        Given le conteur choisit la composition "imp", "poisoner", "washerwoman", "chef", "empath"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        Then le rôle "poisoner" a une demande
        And la nuit attend 1 joueur
        And le rôle "chef" a reçu 0 message
        When le rôle "poisoner" désigne le rôle "chef"
        Then le rôle "chef" a reçu 1 message
        And le rôle "washerwoman" a reçu 1 message
        And le rôle "empath" a reçu 1 message
        And la nuit est résolue sans mort

    Scenario: Une étape ajoutée après la résolution rouvre la nuit
        Given le conteur choisit la composition "imp", "poisoner", "washerwoman", "chef", "empath"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        When le rôle "poisoner" désigne le rôle "chef"
        Then la nuit est résolue sans mort
        When le conteur ajoute une étape à la nuit
        Then la nuit n'est pas résolue

    Scenario: Le Diable tue, quel que soit l'ordre des réponses
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        Then la nuit attend 3 joueurs
        When le rôle "imp" désigne le rôle "monk"
        And le rôle "monk" désigne le rôle "soldier"
        Then la nuit attend 1 joueur
        When le rôle "poisoner" désigne le rôle "soldier"
        Then la nuit est résolue avec la mort du rôle "monk"

    Scenario: Le Moine protège la cible du Diable
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "imp"
        And le rôle "monk" désigne le rôle "mayor"
        And le rôle "imp" désigne le rôle "mayor"
        Then la nuit est résolue sans mort

    Scenario: Le Moine ne peut pas se protéger lui-même
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        Then la demande du rôle "monk" interdit de se désigner soi-même
        And la demande du rôle "imp" permet de se désigner soi-même
        When le rôle "monk" tente de se désigner lui-même
        Then le statut de la réponse est 400
        And le rôle "monk" a une demande

    Scenario: Le Moine empoisonné ne protège pas
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "monk" désigne le rôle "poisoner"
        And le rôle "imp" désigne le rôle "poisoner"
        And le rôle "poisoner" désigne le rôle "monk"
        Then la nuit est résolue avec la mort du rôle "poisoner"

    Scenario: Le Soldat ne meurt pas
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "mayor"
        And le rôle "monk" désigne le rôle "mayor"
        And le rôle "imp" désigne le rôle "soldier"
        Then la nuit est résolue sans mort

    Scenario: Le Diable qui se tue passe la main à un Sbire
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "mayor"
        And le rôle "monk" désigne le rôle "mayor"
        And le rôle "imp" désigne le rôle "imp"
        Then le rôle "imp" est passé au joueur qui était "poisoner"

    Scenario: Une mort annulée n'est plus proposée
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le conteur choisit à la place du rôle "poisoner" le rôle "soldier"
        And le rôle "monk" désigne le rôle "poisoner"
        And le rôle "imp" désigne le rôle "soldier"
        Then la nuit est résolue avec la mort du rôle "soldier"
        # Le conteur annule sa décision pour l'Empoisonneur : la nuit repart d'avant, Diable compris
        When le conteur annule la dernière action
        And le conteur choisit à la place du rôle "poisoner" le rôle "mayor"
        And le conteur choisit à la place du rôle "imp" le rôle "monk"
        And le rôle "monk" désigne le rôle "soldier"
        Then la nuit est résolue avec la mort du rôle "monk"


    # ============================================================================
    # Le Maire attaqué : le conteur décide qui meurt
    # ============================================================================

    Scenario: Le Diable attaque le Maire, le conteur le laisse mourir
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "soldier"
        And le rôle "monk" désigne le rôle "soldier"
        And le rôle "imp" désigne le rôle "mayor"
        Then la nuit attend la décision du conteur pour le Maire
        When le conteur laisse mourir le Maire
        Then la nuit est résolue avec la mort du rôle "mayor"

    Scenario: Un autre joueur meurt à la place du Maire
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "soldier"
        And le rôle "monk" désigne le rôle "soldier"
        And le rôle "imp" désigne le rôle "mayor"
        And le conteur choisit à la place du rôle "mayor_bounce" le rôle "poisoner"
        Then la nuit est résolue avec la mort du rôle "poisoner"

    Scenario: Le conteur décide que personne ne meurt
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "soldier"
        And le rôle "monk" désigne le rôle "soldier"
        And le rôle "imp" désigne le rôle "mayor"
        And le conteur décide que personne ne meurt
        Then la nuit est résolue sans mort

    Scenario: Le report sur le Soldat ne tue personne
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "monk"
        And le rôle "monk" désigne le rôle "poisoner"
        And le rôle "imp" désigne le rôle "mayor"
        And le conteur choisit à la place du rôle "mayor_bounce" le rôle "soldier"
        Then la nuit est résolue sans mort

    Scenario: Le report sur le Diable fait passer le Démon à un Sbire
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "soldier"
        And le rôle "monk" désigne le rôle "soldier"
        And le rôle "imp" désigne le rôle "mayor"
        And le conteur choisit à la place du rôle "mayor_bounce" le rôle "imp"
        Then le rôle "imp" est passé au joueur qui était "poisoner"

    Scenario: Le Maire empoisonné meurt sans décision du conteur
        Given le conteur choisit la composition "imp", "poisoner", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And le conteur termine la nuit sans mort
        And le conteur termine le jour
        When le rôle "poisoner" désigne le rôle "mayor"
        And le rôle "monk" désigne le rôle "soldier"
        And le rôle "imp" désigne le rôle "mayor"
        Then la nuit est résolue avec la mort du rôle "mayor"
