Feature: Table en cours de partie
    Le conteur met la partie en pause, exclut un joueur, passe la main ou ferme la table
    (design C7 23d à 23g, J6 24e et 24g).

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
    # Pause
    # ============================================================================

    Scenario: Rien n'avance pendant la pause
        When le conteur met la partie en pause
        Then le statut de la réponse est 204
        And "Alice" voit la partie en pause
        When le conteur enregistre la nomination de "Bruno" par "Alice"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | GAME_PAUSED |

    Scenario: Les joueurs ne votent pas pendant la pause
        Given le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And le conteur met la partie en pause
        When "Chloe" vote pour
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | GAME_PAUSED |

    Scenario: Le conteur peut encore écrire à un joueur pendant la pause
        Given le conteur met la partie en pause
        When le conteur envoie le message "On reprend dans 5 minutes" à "Alice"
        Then le statut de la réponse est 201

    Scenario: La partie reprend
        Given le conteur met la partie en pause
        When le conteur reprend la partie
        Then le statut de la réponse est 204
        And "Alice" voit la partie reprise
        When le conteur enregistre la nomination de "Bruno" par "Alice"
        Then le statut de la réponse est 201

    Scenario: Seul le conteur met en pause
        When "Alice" met la partie en pause
        Then le statut de la réponse est 403

    Scenario: Annuler une action ne lève pas la pause
        Given le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur met la partie en pause
        When le conteur annule la dernière action
        Then le statut de la réponse est 200
        And "Alice" voit la partie en pause


    # ============================================================================
    # Joueur parti
    # ============================================================================

    Scenario: Un joueur exclu en cours de partie garde sa place
        When "Conteur" exclut "Alice"
        Then le statut de la réponse est 204
        And "Conteur" voit que "Alice" a quitté la table
        When "Alice" consulte la partie
        Then le statut de la réponse est 404

    Scenario: Le conteur annule l'exclusion d'un joueur
        Given "Conteur" exclut "Alice"
        Then le journal propose d'annuler "Exclusion d'un joueur"
        When le conteur annule la dernière action
        Then le statut de la réponse est 200
        And "Conteur" voit que "Alice" est à table
        When "Alice" consulte la partie
        Then le statut de la réponse est 200

    Scenario: Un joueur quitte la table en cours de partie
        When "Alice" quitte la partie
        Then le statut de la réponse est 204
        And "Bruno" voit que "Alice" a quitté la table

    Scenario: Le vote n'attend pas un joueur parti
        Given "Conteur" exclut "Alice"
        And le conteur enregistre la nomination de "Bruno" par "Chloe"
        And le conteur ouvre le vote
        And "Bruno", "Chloe", "David", "Emilie" votent pour
        Then le vote est clos avec 4 voix pour


    # ============================================================================
    # Le conteur quitte la partie
    # ============================================================================

    Scenario: Le conteur passe la main à un joueur
        When le conteur passe la main à "Bruno"
        Then le statut de la réponse est 204
        And "Alice" voit "Bruno" comme conteur
        And "Alice" voit que "Bruno" a quitté la table
        When "Conteur" consulte la partie
        Then le statut de la réponse est 404

    Scenario: Le conteur ferme la table
        When le conteur ferme la table
        Then le statut de la réponse est 204
        And "Alice" voit la partie terminée sans vainqueur

    Scenario: Une table fermée ne se met plus en pause
        Given le conteur ferme la table
        When le conteur met la partie en pause
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | WRONG_PHASE |


    # ============================================================================
    # Suppression de compte
    # ============================================================================

    Scenario: Un compte engagé dans une partie en cours ne peut pas être supprimé
        When "Alice" supprime son compte
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | ACCOUNT_IN_ACTIVE_GAME |
        When "Conteur" supprime son compte
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | ACCOUNT_IN_ACTIVE_GAME |

    Scenario: Une fois la partie terminée, le compte peut être supprimé
        Given le conteur ferme la table
        When "Alice" supprime son compte
        Then le statut de la réponse est 204
        When "Conteur" supprime son compte
        Then le statut de la réponse est 204
