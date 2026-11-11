Feature: Auth
    API authentication workflows

    Background:
        Given la base de données est réinitialisée


    # ============================================================================
    # POST /api/auth/register
    # ============================================================================

    Scenario: Register successfully with valid credentials
        When je m'enregistre avec:
            | pseudo     | register@test.com |
            | password   | securepass        |
        Then le statut de la réponse est 201
        And la réponse contient:
            | pseudo     | register@test.com |
        And le hash du mot de passe n'apparaît pas dans la réponse

    Scenario: Register fails with pseudo too short
        When je m'enregistre avec:
            | pseudo     | abc          |
            | password   | securepass   |
        Then le statut de la réponse est 400

    Scenario: Register fails with password too short
        When je m'enregistre avec:
            | pseudo     | valid@test.com |
            | password   | short          |
        Then le statut de la réponse est 400

    Scenario: Register fails with duplicate pseudo
        When je m'enregistre avec:
            | pseudo     | duplicate@test.com |
            | password   | securepass         |
        And je m'enregistre à nouveau avec:
            | pseudo     | duplicate@test.com |
            | password   | securepass         |
        Then le statut de la réponse est 409


    # ============================================================================
    # POST /api/auth/login
    # ============================================================================

    Scenario: Login successfully with valid credentials
        Given je suis enregistré avec:
            | pseudo   | login@test.com |
            | password | securepass     |
        When je me connecte avec:
            | pseudo   | login@test.com |
            | password | securepass     |
        Then le statut de la réponse est 200
        And la réponse contient un access_token

    Scenario: Login fails with wrong password
        Given je suis enregistré avec:
            | pseudo   | user@test.com |
            | password | correctpass   |
        When je me connecte avec:
            | pseudo   | user@test.com |
            | password | wrongpass     |
        Then le statut de la réponse est 401

    Scenario: Login fails with unknown pseudo
        When je me connecte avec:
            | pseudo   | ghost@test.com |
            | password | anypass        |
        Then le statut de la réponse est 401


    # ============================================================================
    # POST /api/auth/refresh
    # ============================================================================

    Scenario: Refresh token succeeds with valid refresh cookie
        Given je suis enregistré et connecté avec:
            | pseudo   | refresh@test.com |
            | password | securepass       |
        When j'appelle l'endpoint refresh avec le refresh_token cookie
        Then le statut de la réponse est 200
        And la réponse contient un nouvel access_token

    Scenario: Refresh token fails without refresh cookie
        When j'appelle l'endpoint refresh sans cookie
        Then le statut de la réponse est 401

