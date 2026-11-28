Feature: Parties et lobby
    Créer une partie, la rejoindre avec son code, la quitter, exclure un joueur.

    Background:
        Given la base de données est réinitialisée
        And les comptes "Conteur", "Alice", "Bruno" existent
        And "Conteur" a créé une partie de 5 joueurs


    # ============================================================================
    # POST /api/games
    # ============================================================================

    Scenario: Créer une partie sur un script inconnu est refusé
        When "Alice" crée une partie sur le script "inexistant"
        Then le statut de la réponse est 404
        And la réponse contient:
            | code | SCRIPT_NOT_FOUND |


    # ============================================================================
    # POST /api/games/join
    # ============================================================================

    Scenario: Un joueur rejoint la partie avec son code
        When "Alice" rejoint la partie
        Then le statut de la réponse est 200
        When "Conteur" liste les joueurs
        Then le statut de la réponse est 200
        And la réponse contient 1 joueur
        And la liste des joueurs contient "Alice"
        And aucun joueur n'expose de rôle

    Scenario: Le code est insensible à la casse et aux espaces
        When "Alice" rejoint la partie avec le code en minuscules
        Then le statut de la réponse est 200

    Scenario: Un code inconnu est refusé
        When "Alice" rejoint la partie avec le code "ZZZZZZ"
        Then le statut de la réponse est 404
        And la réponse contient:
            | code | ROOM_CODE_NOT_FOUND |

    Scenario: Le conteur ne peut pas être joueur de sa partie
        When "Conteur" rejoint la partie
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | CONFLICT |

    Scenario: Rejoindre deux fois rend la même place
        Given "Alice" rejoint la partie
        When "Alice" rejoint la partie
        Then le statut de la réponse est 200
        And "Alice" a retrouvé sa place
        When "Conteur" liste les joueurs
        Then la réponse contient 1 joueur

    Scenario: Une partie pleine refuse le joueur en trop
        Given les comptes "Chloe", "David", "Emile", "Fanny" existent
        And "Alice" rejoint la partie
        And "Bruno" rejoint la partie
        And "Chloe" rejoint la partie
        And "David" rejoint la partie
        And "Emile" rejoint la partie
        When "Fanny" rejoint la partie
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | GAME_FULL |

    Scenario: Une partie lancée refuse les nouveaux joueurs
        Given la partie est lancée
        When "Alice" rejoint la partie
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | GAME_ALREADY_STARTED |

    Scenario: Un joueur déjà inscrit retrouve sa place après le lancement
        Given "Alice" rejoint la partie
        And la partie est lancée
        When "Alice" rejoint la partie
        Then le statut de la réponse est 200
        And "Alice" a retrouvé sa place

    Scenario: Rejoindre sans être connecté est refusé
        When un visiteur sans compte rejoint la partie
        Then le statut de la réponse est 401
        And la réponse contient:
            | code | UNAUTHORIZED |


    # ============================================================================
    # GET /api/games/{id} et /api/games/{id}/players — réservés aux membres
    # ============================================================================

    Scenario: Un joueur consulte la partie qu'il a rejointe
        Given "Alice" rejoint la partie
        When "Alice" consulte la partie
        Then le statut de la réponse est 200
        When "Alice" liste les joueurs
        Then le statut de la réponse est 200

    Scenario: Un non-membre ne voit ni la partie ni ses joueurs
        When "Bruno" consulte la partie
        Then le statut de la réponse est 404
        And la réponse contient:
            | code | GAME_NOT_FOUND |
        When "Bruno" liste les joueurs
        Then le statut de la réponse est 404
        And la réponse contient:
            | code | GAME_NOT_FOUND |

    Scenario: Mes parties inclut les parties rejointes
        Given "Alice" rejoint la partie
        When "Alice" liste ses parties
        Then le statut de la réponse est 200
        And la réponse contient 1 partie


    # ============================================================================
    # POST /api/games/{id}/leave
    # ============================================================================

    Scenario: Un joueur quitte la partie avant le lancement
        Given "Alice" rejoint la partie
        When "Alice" quitte la partie
        Then le statut de la réponse est 204
        When "Conteur" liste les joueurs
        Then la réponse contient 0 joueur

    Scenario: Un joueur ne peut plus quitter une partie lancée
        Given "Alice" rejoint la partie
        And la partie est lancée
        When "Alice" quitte la partie
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | WRONG_PHASE |

    Scenario: Le conteur ne peut pas quitter sa partie
        When "Conteur" quitte la partie
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | CONFLICT |

    Scenario: Un non-membre ne peut pas quitter la partie
        When "Bruno" quitte la partie
        Then le statut de la réponse est 404
        And la réponse contient:
            | code | GAME_NOT_FOUND |


    # ============================================================================
    # DELETE /api/games/{id}/players/{player_id}
    # ============================================================================

    Scenario: Le conteur exclut un joueur
        Given "Alice" rejoint la partie
        When "Conteur" exclut "Alice"
        Then le statut de la réponse est 204
        When "Conteur" liste les joueurs
        Then la réponse contient 0 joueur
        When "Alice" consulte la partie
        Then le statut de la réponse est 404
        And la réponse contient:
            | code | GAME_NOT_FOUND |

    Scenario: Un joueur exclu du lobby ne peut plus revenir avec le code
        Given "Alice" rejoint la partie
        And "Conteur" exclut "Alice"
        When "Alice" rejoint la partie
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | REMOVED_FROM_GAME |
        When "Bruno" rejoint la partie
        Then le statut de la réponse est 200

    Scenario: Un joueur ne peut pas exclure un autre joueur
        Given "Alice" rejoint la partie
        And "Bruno" rejoint la partie
        When "Bruno" exclut "Alice"
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | FORBIDDEN |

    Scenario: Le conteur ne peut plus exclure après le lancement
        Given "Alice" rejoint la partie
        And la partie est lancée
        When "Conteur" exclut "Alice"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | WRONG_PHASE |
