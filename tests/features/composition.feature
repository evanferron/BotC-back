Feature: Composition choisie par le conteur
    Pendant le lobby, le conteur choisit les rôles en jeu. Sans choix, ils sont tirés au hasard au
    lancement selon la répartition conseillée.

    Background:
        Given la base de données est réinitialisée
        And les comptes "Conteur", "Alice", "Bruno", "Chloe", "David", "Emilie" existent
        And "Conteur" a créé une partie de 5 joueurs
        And "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie


    Scenario: Sans choix, la composition est tirée au lancement
        When "Conteur" consulte la composition
        Then le statut de la réponse est 200
        And la composition sera tirée au hasard
        And la répartition conseillée compte 3 Villageois, 0 Étrangers, 1 Sbires et 1 Démon

    Scenario: Les joueurs reçoivent les rôles choisis
        Given le conteur choisit la composition "imp", "baron", "saint", "recluse", "chef"
        When "Conteur" lance la partie
        And toutes les cartes sont choisies
        Then les rôles en jeu sont "imp", "baron", "saint", "recluse", "chef"

    Scenario: Le conteur change d'avis puis revient au hasard
        When le conteur choisit la composition "imp", "poisoner", "chef", "empath", "monk"
        Then le statut de la réponse est 200
        And la composition contient 5 cartes
        When le conteur revient au tirage au hasard
        Then la composition sera tirée au hasard

    Scenario: Le conteur choisit ce que croit l'Ivrogne
        When le conteur choisit la composition "imp", "poisoner", "drunk", "empath", "monk" où l'Ivrogne croit être "chef"
        Then le statut de la réponse est 200
        And l'Ivrogne croit être "chef"

    Scenario: Sans choix, l'Ivrogne reçoit un Villageois absent
        When le conteur choisit la composition "imp", "poisoner", "drunk", "empath", "monk"
        Then l'Ivrogne croit être un Villageois absent de la partie

    Scenario Outline: Composition injouable
        When le conteur choisit la composition <roles>
        Then le statut de la réponse est 422
        And la réponse contient:
            | code | INVALID_COMPOSITION |

        Examples:
            | roles                                              |
            | "imp", "poisoner", "chef", "empath"                |
            | "imp", "poisoner", "chef", "chef", "monk"          |
            | "poisoner", "spy", "chef", "empath", "monk"        |
            | "imp", "poisoner", "chef", "empath", "inconnu"     |

    Scenario: Un joueur ne choisit pas la composition
        When "Alice" choisit la composition "imp"
        Then le statut de la réponse est 403

    Scenario: La composition est figée après le lancement
        Given "Conteur" a lancé la partie
        When le conteur choisit la composition "imp", "poisoner", "chef", "empath", "monk"
        Then le statut de la réponse est 409


    # ============================================================================
    # Propositions : compositions conseillées et tirage
    # ============================================================================

    Scenario: Le conteur reçoit les compositions conseillées pour sa table
        When "Conteur" demande les compositions conseillées
        Then le statut de la réponse est 200
        And les compositions conseillées sont "discovery", "balanced", "chaos"
        And chaque composition conseillée compte 5 cartes

    Scenario: Le tirage n'est pas enregistré
        When "Conteur" tire une composition au hasard
        Then le statut de la réponse est 200
        And le tirage compte 5 cartes
        When "Conteur" consulte la composition
        Then la composition sera tirée au hasard

    Scenario: Un joueur ne reçoit pas de proposition
        When "Alice" demande les compositions conseillées
        Then le statut de la réponse est 403
        When "Alice" tire une composition au hasard
        Then le statut de la réponse est 403
