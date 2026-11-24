Feature: Moteur de nuit
    Le conteur déroule la nuit étape par étape, les joueurs répondent sans que personne d'autre ne le sache.

    Background:
        Given la base de données est réinitialisée
        And les comptes "Conteur", "Alice", "Bruno", "Chloe", "David", "Emilie" existent
        And "Conteur" a créé une partie de 5 joueurs
        And "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        # Aucun rôle ne choisit ni n'apprend quoi que ce soit la première nuit : les étapes testées
        # sont ajoutées à la main
        And le conteur choisit la composition "imp", "baron", "monk", "soldier", "mayor"
        And "Conteur" a lancé la partie
        And toutes les cartes sont choisies
        # Bruno, qui meurt dans les scénarios, n'est jamais le Démon : la partie continue
        And "Emilie" a le rôle "imp"
        And "Bruno" a le rôle "monk"


    # ============================================================================
    # Génération et vue conteur
    # ============================================================================

    Scenario: La dernière carte prépare les étapes de la première nuit
        When "Conteur" consulte la nuit
        Then le statut de la réponse est 200
        And les étapes suivent l'ordre du script

    Scenario: Un joueur ne voit pas les étapes de la nuit
        When "Alice" consulte la nuit
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | FORBIDDEN |

    Scenario: Un joueur sans demande reçoit une réponse vide
        When "Alice" consulte sa demande
        Then il n'y a aucune demande


    # ============================================================================
    # Demande, réponse et décision du conteur
    # ============================================================================

    Scenario: Le joueur réveillé répond, le conteur accepte
        Given le conteur ajoute une étape "ChooseOnePlayer" pour "Alice"
        When le conteur active cette étape
        Then le statut de la réponse est 204
        When "Alice" consulte sa demande
        Then la demande attend "ChooseOnePlayer"
        When "Bruno" consulte sa demande
        Then il n'y a aucune demande
        When "Alice" désigne "Bruno"
        Then le statut de la réponse est 204
        And l'étape est "Received"
        When le conteur accepte le choix
        Then le statut de la réponse est 204
        And l'étape est "Accepted"
        And l'étape désigne "Bruno"

    Scenario: Le conteur remplace le choix du joueur
        Given le conteur ajoute une étape "ChooseOnePlayer" pour "Alice"
        And le conteur active cette étape
        And "Alice" désigne "Bruno"
        When le conteur remplace le choix par "Chloe"
        Then le statut de la réponse est 204
        And l'étape est "Modified"
        And l'étape désigne "Chloe"

    Scenario: Le conteur choisit à la place du joueur, la demande se ferme
        Given le conteur ajoute une étape "ChooseOnePlayer" pour "Alice"
        And le conteur active cette étape
        When le conteur remplace le choix par "David"
        Then le statut de la réponse est 204
        When "Alice" consulte sa demande
        Then il n'y a aucune demande

    Scenario: Un autre joueur ne peut pas répondre à la place du joueur réveillé
        Given le conteur ajoute une étape "ChooseOnePlayer" pour "Alice"
        And le conteur active cette étape
        When "Bruno" désigne "Chloe"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | INVALID_STEP_STATE |
        And l'étape est "WaitingPlayer"

    Scenario: Un choix au mauvais format est refusé
        Given le conteur ajoute une étape "ChooseTwoPlayers" pour "Alice"
        And le conteur active cette étape
        When "Alice" désigne "Bruno"
        Then le statut de la réponse est 400
        And la réponse contient:
            | code | BAD_REQUEST |
        When "Alice" désigne "Alice" et "Alice"
        Then le statut de la réponse est 400
        And la réponse contient:
            | code | BAD_REQUEST |
        When "Alice" désigne "Bruno" et "Chloe"
        Then le statut de la réponse est 204

    Scenario: Une étape non activée n'attend pas de réponse
        Given le conteur ajoute une étape "ChooseOnePlayer" pour "Alice"
        When "Alice" désigne "Bruno"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | INVALID_STEP_STATE |
        And l'étape est "Pending"

    Scenario: Le conteur passe une étape
        Given le conteur ajoute une étape "ChooseOnePlayer" pour "Alice"
        When le conteur passe cette étape
        Then le statut de la réponse est 204
        And l'étape est "Skipped"
        When le conteur active cette étape
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | INVALID_STEP_STATE |


    # ============================================================================
    # Messages du conteur
    # ============================================================================

    Scenario: Un message n'est reçu que par son destinataire
        When le conteur envoie le message "Un Sbire est assis à côté de vous" à "Alice"
        Then le statut de la réponse est 201
        When "Alice" lit ses messages
        Then la réponse contient 1 message
        When "Bruno" lit ses messages
        Then la réponse contient 0 message


    # ============================================================================
    # Fin de nuit et nuit suivante
    # ============================================================================

    Scenario: La nuit se termine même s'il reste des étapes
        When le conteur termine la nuit avec la mort de "Bruno"
        Then le statut de la réponse est 200
        And la partie est en "Day"
        And "Bruno" est mort

    Scenario: Une nuit suivante se joue après le jour
        Given le conteur termine la nuit avec la mort de "Bruno"
        When le conteur fait tomber la nuit
        Then le statut de la réponse est 204
        And la partie est en "Night"
        And la partie est à la manche 2
        When "Conteur" consulte la nuit
        Then les étapes suivent l'ordre du script
        When le conteur termine la nuit sans mort
        Then la partie est en "Day"
