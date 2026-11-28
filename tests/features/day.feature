Feature: Jour et vote
    Le conteur mène le conseil, les joueurs votent dans l'appli. Votes publics et définitifs,
    exécution à la fin du jour, Vierge et Maire appliqués automatiquement.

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


    # ============================================================================
    # Nomination
    # ============================================================================

    Scenario: Une nomination ouvre le conseil
        Given le conteur termine la nuit sans mort
        When le conteur enregistre la nomination de "Bruno" par "Alice"
        Then le statut de la réponse est 201
        And la partie est en "Council"

    Scenario: Un joueur ne nomme qu'une fois par jour
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        When le conteur enregistre la nomination de "Chloe" par "Alice"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | NOMINATION_NOT_ALLOWED |

    Scenario: Un joueur n'est nommé qu'une fois par jour
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        When le conteur enregistre la nomination de "Bruno" par "Chloe"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | NOMINATION_NOT_ALLOWED |

    Scenario: Un mort ne peut pas nommer
        Given le conteur termine la nuit avec la mort de "Alice"
        When le conteur enregistre la nomination de "Bruno" par "Alice"
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | NOMINATION_NOT_ALLOWED |

    Scenario: Un joueur ne peut pas enregistrer de nomination
        Given le conteur termine la nuit sans mort
        When "Alice" enregistre la nomination de "Bruno" par "Alice"
        Then le statut de la réponse est 403


    # ============================================================================
    # Vote
    # ============================================================================

    Scenario: Le vote se clôt tout seul quand tout le monde a voté
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And la partie est en "Voting"
        When "Alice" vote pour
        And "Bruno" vote pour
        And "Chloe" vote pour
        And "David" vote contre
        Then la partie est en "Voting"
        When "Emilie" vote contre
        Then la partie est en "Council"
        And le vote est clos avec 3 voix pour
        And "Bruno" est sur l'échafaud

    Scenario: Un joueur parti ne relève pas le seuil
        Given le conteur termine la nuit sans mort
        And "Conteur" exclut "Emilie"
        Then le seuil d'exécution est de 2 voix
        Given le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Bruno" votent pour
        And "Chloe" vote contre
        When "David" vote contre
        Then le vote est clos avec 2 voix pour
        And "Bruno" est sur l'échafaud

    Scenario: Le conteur ne vote pas
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        When "Conteur" vote pour
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | FORBIDDEN |

    Scenario: Un vote est définitif
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And "Alice" vote pour
        When "Alice" vote contre
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | ALREADY_VOTED |

    Scenario: Le conteur clôt le vote, les absents comptent contre
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And "Alice" vote pour
        And "Chloe" vote pour
        When le conteur clôt le vote
        Then le statut de la réponse est 204
        And le vote est clos avec 2 voix pour
        And personne n'est sur l'échafaud

    Scenario: On ne vote pas sur un vote clos
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And le conteur clôt le vote
        When "Alice" vote pour
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | INVALID_NOMINATION_STATE |

    Scenario: Une égalité au plus haut score vide l'échafaud
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Bruno", "Chloe" votent pour
        And le conteur clôt le vote
        And le conteur enregistre la nomination de "Chloe" par "David"
        And le conteur ouvre le vote
        And "Alice", "Bruno", "Chloe" votent pour
        When le conteur clôt le vote
        Then personne n'est sur l'échafaud


    # ============================================================================
    # Vote fantôme
    # ============================================================================

    Scenario: Un mort qui vote pour consomme son vote fantôme
        Given le conteur termine la nuit avec la mort de "Alice"
        And le conteur enregistre la nomination de "Bruno" par "Chloe"
        And le conteur ouvre le vote
        When "Alice" vote pour
        Then le statut de la réponse est 204
        And "Alice" n'a plus de vote fantôme
        Given le conteur clôt le vote
        And le conteur enregistre la nomination de "David" par "Bruno"
        And le conteur ouvre le vote
        When "Alice" vote pour
        Then le statut de la réponse est 403
        And la réponse contient:
            | code | CANNOT_VOTE |

    Scenario: Un mort qui vote contre garde son vote fantôme
        Given le conteur termine la nuit avec la mort de "Alice"
        And le conteur enregistre la nomination de "Bruno" par "Chloe"
        And le conteur ouvre le vote
        When "Alice" vote contre
        Then le statut de la réponse est 204
        And "Alice" a encore son vote fantôme

    Scenario: Annuler un vote en cours rend le vote fantôme
        Given le conteur termine la nuit avec la mort de "Alice"
        And le conteur enregistre la nomination de "Bruno" par "Chloe"
        And le conteur ouvre le vote
        And "Alice" vote pour
        When le conteur annule la nomination
        Then le statut de la réponse est 204
        And "Alice" a encore son vote fantôme
        And la partie est en "Council"


    # ============================================================================
    # Fin du jour
    # ============================================================================

    Scenario: Le joueur sur l'échafaud est exécuté à la fin du jour
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Bruno", "Chloe" votent pour
        And le conteur clôt le vote
        When le conteur termine le jour
        Then le statut de la réponse est 200
        And "Bruno" est mort
        And la partie est en "Night"
        And la partie est à la manche 2

    Scenario: Le conteur peut ne pas exécuter
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Bruno", "Chloe" votent pour
        And le conteur clôt le vote
        When le conteur termine le jour sans exécuter
        Then "Bruno" est vivant
        And la partie est en "Night"

    Scenario: On ne termine pas le jour pendant un vote
        Given le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur ouvre le vote
        When le conteur termine le jour
        Then le statut de la réponse est 409
        And la réponse contient:
            | code | WRONG_PHASE |


    # ============================================================================
    # Vierge et Maire
    # ============================================================================

    Scenario: La Vierge exécute le Villageois qui la nomme et la nuit tombe
        Given "Bruno" a le rôle "virgin"
        And le conteur termine la nuit sans mort
        When le conteur enregistre la nomination de "Bruno" par "Alice"
        Then le statut de la réponse est 201
        And la Vierge a exécuté "Alice"
        And "Alice" est mort
        And la partie est en "Night"

    Scenario: La Vierge ne fait rien si celui qui nomme n'est pas un Villageois
        Given "Bruno" a le rôle "virgin"
        And "Alice" a le rôle "drunk"
        And le conteur termine la nuit sans mort
        When le conteur enregistre la nomination de "Bruno" par "Alice"
        Then le statut de la réponse est 201
        And "Alice" est vivant
        And la partie est en "Council"

    Scenario: La Vierge ne se déclenche qu'à sa première nomination
        Given "Bruno" a le rôle "virgin"
        And "Alice" a le rôle "recluse"
        And le conteur termine la nuit sans mort
        And le conteur enregistre la nomination de "Bruno" par "Alice"
        And le conteur termine le jour
        And le conteur termine la nuit sans mort
        When le conteur enregistre la nomination de "Bruno" par "Chloe"
        Then "Chloe" est vivant
        And la partie est en "Council"

    Scenario: Le conteur neutralise la Vierge empoisonnée
        Given "Bruno" a le rôle "virgin"
        And le conteur termine la nuit sans mort
        When le conteur enregistre la nomination de "Bruno" par "Alice" en neutralisant les capacités
        Then "Alice" est vivant
        And la partie est en "Council"

    Scenario: La Vierge empoisonnée ne se déclenche pas
        Given "Bruno" a le rôle "virgin"
        And le conteur pose les statuts "Poisoned" sur "Bruno"
        And le conteur termine la nuit sans mort
        When le conteur enregistre la nomination de "Bruno" par "Alice"
        Then "Alice" est vivant
        And la partie est en "Council"

    Scenario: Le Maire ivre ne fait pas gagner son équipe
        Given "Alice" a le rôle "mayor"
        And le conteur pose les statuts "Drunk" sur "Alice"
        And le conteur termine la nuit avec la mort de "Chloe"
        And "David" est mort pendant la nuit
        When le conteur termine le jour
        Then la partie est en "Night"

    Scenario: Le Maire fait gagner son équipe à trois vivants sans exécution
        Given "Alice" a le rôle "mayor"
        And le conteur termine la nuit avec la mort de "Chloe"
        And "David" est mort pendant la nuit
        When le conteur termine le jour
        Then la partie est en "Ended"
        And le camp "Good" a gagné
        And la raison de la fin est "Le Maire : trois joueurs en vie et aucune exécution."

    Scenario: Le Maire ne gagne pas s'il y a une exécution
        Given "Alice" a le rôle "mayor"
        And "Bruno" est mort pendant la nuit
        And le conteur termine la nuit avec la mort de "Chloe"
        And le conteur enregistre la nomination de "David" par "Alice"
        And le conteur ouvre le vote
        And "Alice", "Emilie" votent pour
        And le conteur clôt le vote
        When le conteur termine le jour
        Then "David" est mort
        # Deux vivants après l'exécution : le mauvais camp gagne, pas le Maire
        And la partie est en "Ended"
        And le camp "Evil" a gagné


    # ============================================================================
    # Pourfendeur : annoncé à voix haute, saisi par le conteur
    # ============================================================================

    Scenario: Le Pourfendeur tue le Démon et le bon camp gagne
        Given "Alice" a le rôle "slayer"
        And le conteur termine la nuit sans mort
        When le conteur note que "Alice" pourfend "Emilie"
        Then le statut de la réponse est 200
        And le tir tue
        And "Emilie" est mort
        And la partie est en "Ended"
        And le camp "Good" a gagné

    Scenario: Pourfendre le Saint qui passe pour le Démon n'est pas une exécution
        Given "Alice" a le rôle "slayer"
        And "Bruno" a le rôle "saint"
        And "Bruno" passe pour le rôle "imp"
        And le conteur termine la nuit sans mort
        When le conteur note que "Alice" pourfend "Bruno"
        Then le tir tue
        And la partie est en "Night"

    Scenario: Le Pourfendeur qui ne vise pas le Démon ne fait rien
        Given "Alice" a le rôle "slayer"
        And le conteur termine la nuit sans mort
        When le conteur note que "Alice" pourfend "Bruno"
        Then le tir échoue
        And "Bruno" est vivant
        And la partie est en "Day"

    Scenario: Un faux Pourfendeur ne fait rien
        Given le conteur termine la nuit sans mort
        When le conteur note que "David" pourfend "Emilie"
        Then le tir échoue
        And "Emilie" est vivant

    Scenario: Le Pourfendeur ne tire qu'une fois
        Given "Alice" a le rôle "slayer"
        And le conteur termine la nuit sans mort
        And le conteur note que "Alice" pourfend "Bruno"
        When le conteur note que "Alice" pourfend "Emilie"
        Then le tir échoue
        And "Emilie" est vivant

    Scenario: Le Pourfendeur empoisonné ne tue pas
        Given "Alice" a le rôle "slayer"
        And le conteur pose les statuts "Poisoned" sur "Alice"
        And le conteur termine la nuit sans mort
        When le conteur note que "Alice" pourfend "Emilie"
        Then le tir échoue

    Scenario: La Femme écarlate remplace le Démon pourfendu, la nuit tombe
        Given "Alice" a le rôle "slayer"
        And "David" a le rôle "scarlet_woman"
        And le conteur termine la nuit sans mort
        When le conteur note que "Alice" pourfend "Emilie"
        Then le tir tue
        And la partie est en "Night"
        And le grimoire donne le rôle "imp" à "David"
