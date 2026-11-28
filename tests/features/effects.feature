Feature: Effets automatiques de la nuit
    Les choix de nuit posent eux-mêmes les statuts : le conteur n'a rien à reporter.

    Background:
        Given la base de données est réinitialisée
        And les comptes "Conteur", "Alice", "Bruno", "Chloe", "David", "Emilie" existent
        And "Conteur" a créé une partie de 5 joueurs
        And "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie


    Scenario: La fausse piste est tirée parmi le bon camp si la Diseuse est en jeu
        Given le conteur choisit la composition "imp", "poisoner", "fortune_teller", "empath", "monk"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        Then un seul joueur du bon camp porte le statut "RedHerring"

    Scenario: Pas de fausse piste sans Diseuse
        Given le conteur choisit la composition "imp", "poisoner", "chef", "empath", "monk"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        Then personne ne porte le statut "RedHerring"

    # Une étape ajoutée à la main attend la décision du conteur : son effet n'est appliqué qu'une fois
    # le choix accepté (une étape du script l'est dès que son tour vient, voir autopilot.feature)
    Scenario: L'Empoisonneur empoisonne une fois son choix accepté
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "poisoner"
        And le conteur ajoute une étape "ChooseOnePlayer" du rôle "poisoner" pour "Alice"
        And le conteur active cette étape
        When "Alice" désigne "Bruno"
        Then personne ne porte le statut "Poisoned"
        When le conteur accepte le choix
        Then le grimoire donne les statuts "Poisoned" à "Bruno"

    Scenario: Le conteur déplace ou annule le poison
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "poisoner"
        And le conteur ajoute une étape "ChooseOnePlayer" du rôle "poisoner" pour "Alice"
        And le conteur active cette étape
        And "Alice" désigne "Bruno"
        When le conteur remplace le choix par "Chloe"
        Then le grimoire donne les statuts "Poisoned" à "Chloe"
        And le grimoire donne les statuts "" à "Bruno"

    Scenario: Un choix ignoré ne pose rien
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "poisoner"
        And le conteur ajoute une étape "ChooseOnePlayer" du rôle "poisoner" pour "Alice"
        And le conteur active cette étape
        And "Alice" désigne "Bruno"
        When le conteur ignore le choix
        Then personne ne porte le statut "Poisoned"

    Scenario: Le Moine protège le joueur choisi
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "monk"
        And le conteur ajoute une étape "ChooseOnePlayer" du rôle "monk" pour "Alice"
        And le conteur active cette étape
        And "Alice" désigne "Bruno"
        When le conteur accepte le choix
        Then le grimoire donne les statuts "Protected" à "Bruno"

    Scenario: L'Ivrogne qui se croit Moine ne protège personne
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "drunk"
        And le conteur ajoute une étape "ChooseOnePlayer" du rôle "monk" pour "Alice"
        And le conteur active cette étape
        When "Alice" désigne "Bruno"
        Then personne ne porte le statut "Protected"

    Scenario: Le Moine empoisonné ne protège personne
        Given le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        And "Alice" a le rôle "monk"
        And le conteur pose les statuts "Poisoned" sur "Alice"
        And le conteur ajoute une étape "ChooseOnePlayer" du rôle "monk" pour "Alice"
        And le conteur active cette étape
        When "Alice" désigne "Bruno"
        Then personne ne porte le statut "Protected"
