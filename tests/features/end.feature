Feature: Fin de partie
    Le conteur déclare le camp vainqueur, tous les rôles sont révélés, la partie est verrouillée.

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
        And le conteur termine la nuit sans mort


    # ============================================================================
    # Déclarer la fin
    # ============================================================================

    Scenario: Le conteur déclare la victoire de la bonne équipe
        When le conteur termine la partie : victoire "Good", "Le Démon a été exécuté."
        Then le statut de la réponse est 200
        And la partie est en "Ended"
        And le camp "Good" a gagné
        And la raison de la fin est "Le Démon a été exécuté."

    Scenario: Changer seulement le camp garde la raison annoncée
        Given le conteur termine la partie : victoire "Good", "Le Démon a été exécuté."
        When le conteur termine la partie : victoire "Evil"
        Then le camp "Evil" a gagné
        And la raison de la fin est "Le Démon a été exécuté."

    Scenario: Un joueur ne termine pas la partie
        When "Alice" termine la partie : victoire "Evil"
        Then le statut de la réponse est 403

    Scenario: Une partie pas encore lancée ne se termine pas
        Given "Conteur" a créé une partie de 5 joueurs
        When le conteur termine la partie : victoire "Good", "Test"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | WRONG_PHASE |

    Scenario: Le conteur change le camp après la fin
        Given le conteur termine la partie : victoire "Good", "Le Démon a été exécuté."
        When le conteur termine la partie : victoire "Evil", "Deux joueurs en vie."
        Then le statut de la réponse est 200
        And le camp "Evil" a gagné
        And la raison de la fin est "Deux joueurs en vie."


    # ============================================================================
    # Rôles révélés
    # ============================================================================

    Scenario: Les rôles restent secrets tant que la partie n'est pas finie
        When "Alice" consulte le récapitulatif
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | WRONG_PHASE |

    Scenario: Tous les rôles sont révélés à la fin
        Given le conteur termine la partie : victoire "Good", "Le Démon a été exécuté."
        When "Alice" consulte le récapitulatif
        Then le statut de la réponse est 200
        And le récapitulatif révèle le rôle "imp" de "Emilie"
        And le récapitulatif révèle le rôle "poisoner" de "David"

    Scenario: Le récapitulatif montre le rôle que l'Ivrogne croyait avoir
        Given "Alice" a le rôle "drunk"
        And le conteur corrige "Alice" avec:
            | shown_role_id | chef |
        And le conteur termine la partie : victoire "Evil"
        When "Bruno" consulte le récapitulatif
        Then le récapitulatif révèle le rôle "drunk" de "Alice"
        And le récapitulatif indique que "Alice" croyait être "chef"


    # ============================================================================
    # Partie verrouillée
    # ============================================================================

    Scenario: Une partie terminée refuse les nominations
        Given le conteur termine la partie : victoire "Good"
        When le conteur enregistre la nomination de "Bruno" par "Alice"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | WRONG_PHASE |

    Scenario: Une partie terminée refuse les corrections
        Given le conteur termine la partie : victoire "Good"
        When le conteur corrige "Alice" avec:
            | is_alive | false |
        Then le statut de la réponse est 409

    Scenario: Une partie terminée refuse les messages du conteur
        Given le conteur termine la partie : victoire "Good"
        When le conteur envoie le message "Bonjour" à "Alice"
        Then le statut de la réponse est 409


    # ============================================================================
    # Fin détectée automatiquement
    # ============================================================================

    Scenario: Le Démon exécuté fait gagner le bon camp
        Given le conteur enregistre la nomination de "Emilie" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Bruno", "Chloe" votent pour
        And le conteur clôt le vote
        When le conteur termine le jour
        Then la partie est en "Ended"
        And le camp "Good" a gagné
        And la raison de la fin est "Le Démon est mort."

    Scenario: La Femme écarlate remplace le Démon exécuté
        Given "David" a le rôle "scarlet_woman"
        And le conteur enregistre la nomination de "Emilie" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Bruno", "Chloe" votent pour
        And le conteur clôt le vote
        When le conteur termine le jour
        Then la partie est en "Night"
        And le grimoire donne le rôle "imp" à "David"

    Scenario: La Femme écarlate remplace le Démon mort à l'aube
        Given "David" a le rôle "scarlet_woman"
        And le conteur termine le jour
        When le conteur termine la nuit avec la mort de "Emilie"
        Then la partie est en "Day"
        And le grimoire donne le rôle "imp" à "David"

    Scenario: Le Saint exécuté fait perdre le bon camp
        Given "Bruno" a le rôle "saint"
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Chloe", "David" votent pour
        And le conteur clôt le vote
        When le conteur termine le jour
        Then la partie est en "Ended"
        And le camp "Evil" a gagné
        And la raison de la fin est "Le Saint a été exécuté."

    Scenario: Le Saint empoisonné peut être exécuté sans perdre
        Given "Bruno" a le rôle "saint"
        And le conteur pose les statuts "Poisoned" sur "Bruno"
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Chloe", "David" votent pour
        And le conteur clôt le vote
        When le conteur termine le jour
        Then la partie est en "Night"

    Scenario: Le Démon tué la nuit fait gagner le bon camp à l'aube
        Given le conteur fait tomber la nuit
        When le conteur termine la nuit avec la mort de "Emilie"
        Then la partie est en "Ended"
        And le camp "Good" a gagné

    Scenario: Deux vivants à l'aube font gagner le mauvais camp
        Given le conteur fait tomber la nuit
        And "Bruno" est mort pendant la nuit
        And "Chloe" est mort pendant la nuit
        When le conteur termine la nuit avec la mort de "Alice"
        Then la partie est en "Ended"
        And le camp "Evil" a gagné
        And la raison de la fin est "Il ne reste que deux joueurs en vie."
