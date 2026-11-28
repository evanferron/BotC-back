Feature: Auth
    API d'authentification : inscription, connexion, renouvellement du token

    Background:
        Given la base de données est réinitialisée


    # ============================================================================
    # POST /api/auth/register
    # ============================================================================

    Scenario: S'inscrire avec succès
        When je m'enregistre avec:
            | pseudo   | register_player |
            | password | securepass      |
        Then le statut de la réponse est 201
        And la réponse contient:
            | pseudo | register_player |
        And le hash du mot de passe n'apparaît pas dans la réponse

    Scenario: S'inscrire avec un pseudo trop court échoue
        When je m'enregistre avec:
            | pseudo   | abc        |
            | password | securepass |
        Then le statut de la réponse est 422
        And la réponse contient:
            | code | VALIDATION_FAILED |
        And la réponse signale une erreur sur le champ "pseudo"

    Scenario: S'inscrire avec un mot de passe trop court échoue
        When je m'enregistre avec:
            | pseudo   | valid_player |
            | password | short        |
        Then le statut de la réponse est 422
        And la réponse contient:
            | code | VALIDATION_FAILED |
        And la réponse signale une erreur sur le champ "password"

    Scenario: S'inscrire avec un pseudo déjà utilisé échoue
        When je m'enregistre avec:
            | pseudo   | duplicate_player |
            | password | securepass       |
        And je m'enregistre à nouveau avec:
            | pseudo   | duplicate_player |
            | password | securepass       |
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | PSEUDO_ALREADY_USED |

    Scenario: Le pseudo est unique sans tenir compte de la casse
        When je m'enregistre avec:
            | pseudo   | Casse_Player |
            | password | securepass   |
        And je m'enregistre à nouveau avec:
            | pseudo   | casse_player |
            | password | securepass   |
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | PSEUDO_ALREADY_USED |


    # ============================================================================
    # POST /api/auth/login
    # ============================================================================

    Scenario: Se connecter sans respecter la casse du pseudo
        Given je suis enregistré avec:
            | pseudo   | Casse_Login |
            | password | securepass  |
        When je me connecte avec:
            | pseudo   | casse_login |
            | password | securepass  |
        Then le statut de la réponse est 200

    Scenario: Se connecter avec succès
        Given je suis enregistré avec:
            | pseudo   | login_player |
            | password | securepass   |
        When je me connecte avec:
            | pseudo   | login_player |
            | password | securepass   |
        Then le statut de la réponse est 200
        And la réponse contient un access_token

    Scenario: Se connecter avec un mauvais mot de passe échoue
        Given je suis enregistré avec:
            | pseudo   | user_player |
            | password | correctpass |
        When je me connecte avec:
            | pseudo   | user_player |
            | password | wrongpass   |
        Then le statut de la réponse est 401
        And la réponse contient:
            | code | INVALID_CREDENTIALS |

    Scenario: Se connecter avec un pseudo inconnu échoue
        When je me connecte avec:
            | pseudo   | ghost_player |
            | password | anypass      |
        Then le statut de la réponse est 401
        And la réponse contient:
            | code | INVALID_CREDENTIALS |


    # ============================================================================
    # POST /api/auth/refresh
    # ============================================================================

    Scenario: Renouveler le token avec le cookie de refresh
        Given je suis enregistré et connecté avec:
            | pseudo   | refresh_player |
            | password | securepass     |
        When j'appelle l'endpoint refresh avec le refresh_token cookie
        Then le statut de la réponse est 200
        And la réponse contient un nouvel access_token

    Scenario: Renouveler le token après suppression du compte échoue
        Given je suis connecté en tant que "deleted_player" avec le mot de passe "securepass"
        When je supprime mon compte
        And j'appelle l'endpoint refresh avec le refresh_token cookie
        Then le statut de la réponse est 401
        And la réponse contient:
            | code | INVALID_TOKEN |

    Scenario: Renouveler le token sans cookie de refresh échoue
        When j'appelle l'endpoint refresh sans cookie
        Then le statut de la réponse est 401
        And la réponse contient:
            | code | UNAUTHORIZED |

