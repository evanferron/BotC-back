Feature: Scripts
    Catalogue des scripts et de leurs rôles publics

    Background:
        Given la base de données est réinitialisée


    # ============================================================================
    # GET /api/scripts
    # ============================================================================

    Scenario: Lister les scripts
        Given je suis connecté en tant que "script_reader" avec le mot de passe "securepass"
        When je liste les scripts
        Then le statut de la réponse est 200
        And la liste des scripts contient "trouble_brewing"

    Scenario: Lister les scripts sans authentification échoue
        When je liste les scripts sans token
        Then le statut de la réponse est 401
        And la réponse contient:
            | code | UNAUTHORIZED |


    # ============================================================================
    # GET /api/scripts/:id
    # ============================================================================

    Scenario: Récupérer les rôles de Trouble Brewing
        Given je suis connecté en tant que "script_reader" avec le mot de passe "securepass"
        When je récupère le script "trouble_brewing"
        Then le statut de la réponse est 200
        And la réponse contient:
            | id   | trouble_brewing |
            | name | Trouble Brewing |
        And le script compte 22 rôles
        And le script compte 13 rôles de type "Townsfolk"
        And le script compte 4 rôles de type "Outsider"
        And le script compte 4 rôles de type "Minion"
        And le script compte 1 rôles de type "Demon"

    Scenario: Les rôles d'un script ne révèlent pas les consignes de nuit
        Given je suis connecté en tant que "script_reader" avec le mot de passe "securepass"
        When je récupère le script "trouble_brewing"
        Then le statut de la réponse est 200
        And aucun rôle du script n'expose l'ordre de nuit

    Scenario: Récupérer un script inconnu retourne 404
        Given je suis connecté en tant que "script_reader" avec le mot de passe "securepass"
        When je récupère le script "inconnu"
        Then le statut de la réponse est 404
        And la réponse contient:
            | code | SCRIPT_NOT_FOUND |
