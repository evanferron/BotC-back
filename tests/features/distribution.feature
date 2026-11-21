Feature: Lancement et distribution
    Le conteur lance la partie, puis chaque joueur choisit une carte face cachée à son tour.

    Background:
        Given la base de données est réinitialisée
        And les comptes "Conteur", "Alice", "Bruno", "Chloe", "David", "Emilie" existent
        And "Conteur" a créé une partie de 5 joueurs


    # ============================================================================
    # POST /api/games/{id}/start
    # ============================================================================

    Scenario: Le conteur lance une table complète
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        When "Conteur" lance la partie
        Then le statut de la réponse est 200
        And la partie est en "Distribution"

    Scenario: Une table incomplète ne peut pas être lancée
        Given "Alice", "Bruno" rejoignent la partie
        When "Conteur" lance la partie
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | TABLE_INCOMPLETE |
        And la partie est en "Lobby"

    Scenario: Un joueur ne peut pas lancer la partie
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        When "Alice" lance la partie
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | FORBIDDEN |

    Scenario: Une partie lancée ne peut pas être relancée
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        When "Conteur" lance la partie
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | GAME_ALREADY_STARTED |


    # ============================================================================
    # GET /api/games/{id}/cards
    # ============================================================================

    Scenario: Un joueur voit les cartes sans leur rôle
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        When "Alice" consulte les cartes
        Then le statut de la réponse est 200
        And il y a 5 cartes face cachée
        And aucune carte n'expose de rôle

    Scenario: Le conteur voit le rôle de chaque carte
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        When "Conteur" consulte les cartes
        Then le statut de la réponse est 200
        And chaque carte montre son rôle


    # ============================================================================
    # POST /api/games/{id}/cards/{position}/pick
    # ============================================================================

    Scenario: Le joueur dont c'est le tour choisit une carte
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        When le joueur dont c'est le tour choisit une carte libre
        Then le statut de la réponse est 200
        And la réponse donne le rôle choisi

    Scenario: Un joueur ne peut pas choisir hors de son tour
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        When un joueur qui n'a pas la main choisit une carte libre
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | NOT_YOUR_TURN |

    Scenario: Une carte déjà prise est refusée
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        And le joueur dont c'est le tour choisit une carte libre
        When le joueur dont c'est le tour choisit une carte déjà prise
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | CARD_NOT_AVAILABLE |

    Scenario: Le conteur choisit à la place du joueur dont c'est le tour
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        When le conteur choisit une carte pour le joueur dont c'est le tour
        Then le statut de la réponse est 200

    Scenario: La dernière carte lance la première nuit
        Given "Alice", "Bruno", "Chloe", "David", "Emilie" rejoignent la partie
        And "Conteur" a lancé la partie
        When toutes les cartes sont choisies
        Then la partie est en "FirstNight"
        And "Alice" voit son rôle
        And "Emilie" voit son rôle


    # ============================================================================
    # POST /api/games/{id}/dev/fill (hors production)
    # ============================================================================

    Scenario: Le conteur complète la table avec les comptes de test
        Given "Alice" rejoint la partie
        When "Conteur" remplit la table avec les comptes de test
        Then le statut de la réponse est 200
        And la réponse contient 5 joueurs
        When "Conteur" lance la partie
        Then le statut de la réponse est 200

    Scenario: Un joueur ne peut pas remplir la table
        Given "Alice" rejoint la partie
        When "Alice" remplit la table avec les comptes de test
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | FORBIDDEN |
