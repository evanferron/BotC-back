Feature: Users
    API de gestion des utilisateurs

    Background:
        Given la base de données est réinitialisée


    # ============================================================================
    # GET /api/users
    # ============================================================================

    Scenario: Lister les utilisateurs en étant authentifié
        Given je suis connecté en tant que "user_player" avec le mot de passe "securepass"
        When je liste les utilisateurs
        Then le statut de la réponse est 200
        And la réponse est une liste de 1 utilisateur

    Scenario: Lister les utilisateurs sans authentification échoue
        When je liste les utilisateurs sans token
        Then le statut de la réponse est 401
        And la réponse contient:
            | code | UNAUTHORIZED |


    # ============================================================================
    # GET /api/users/:id
    # ============================================================================

    Scenario: Récupérer un utilisateur par son id avec succès
        Given je suis connecté en tant que "getbyid_player" avec le mot de passe "securepass"
        When je récupère mon profil par son id
        Then le statut de la réponse est 200
        And la réponse contient:
            | pseudo | getbyid_player |

    Scenario: Récupérer un utilisateur inexistant retourne 404
        Given je suis connecté en tant que "user_player" avec le mot de passe "securepass"
        When je récupère l'utilisateur avec l'id "00000000-0000-0000-0000-000000000000"
        Then le statut de la réponse est 404
        And la réponse contient:
            | code | USER_NOT_FOUND |


    # ============================================================================
    # PUT /api/users/:id
    # ============================================================================

    Scenario: Modifier son propre profil avec succès
        Given je suis connecté en tant que "update_player" avec le mot de passe "securepass"
        When je modifie mon profil avec:
            | pseudo | updated_player |
        Then le statut de la réponse est 200
        And la réponse contient:
            | pseudo | updated_player |

    Scenario: Modifier son pseudo pour un pseudo déjà utilisé échoue
        Given je suis connecté en tant que "taken_player" avec le mot de passe "securepass"
        And je suis connecté en tant que "update_player" avec le mot de passe "securepass"
        When je modifie mon profil avec:
            | pseudo | taken_player |
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | PSEUDO_ALREADY_USED |

    Scenario: Modifier le profil d'un autre utilisateur est interdit
        Given je suis connecté en tant que "user_a_player" avec le mot de passe "securepass"
        And je suis connecté en tant que "user_b_player" avec le mot de passe "securepass"
        When je modifie le profil de "user_a_player" avec:
            | pseudo | hacked_player |
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | FORBIDDEN |


    # ============================================================================
    # DELETE /api/users/:id
    # ============================================================================

    Scenario: Supprimer son propre compte avec succès
        Given je suis connecté en tant que "delete_player" avec le mot de passe "securepass"
        When je supprime mon compte
        Then le statut de la réponse est 204

    Scenario: Supprimer le compte d'un autre utilisateur est interdit
        Given je suis connecté en tant que "victim_player" avec le mot de passe "securepass"
        And je suis connecté en tant que "attacker_player" avec le mot de passe "securepass"
        When je supprime le compte de "victim_player"
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | FORBIDDEN |
