# SPDX-License-Identifier: GPL-3.0-or-later
# InLines translations: common words, tabs, messages from the background service.
# K(id, english, de, es, fr, it, nb, nn, br = Portuguese (Brazil), pt = Portuguese (Portugal))
#
# Words used throughout:
#   vault        de Tresor · es bóveda · fr coffre · it cassaforte · nb hvelv · nn kvelv · pt cofre
#   device       de Gerät · es/it/pt dispositivo · fr appareil · nb enhet · nn eining
#   pair         de koppeln · es vincular · fr associer · it associare · nb koble sammen · nn kople saman
#                · br parear · pt emparelhar
#   database     de Datenbank · es base de datos · fr base de données · it database · nb/nn database
#                · br banco de dados · pt base de dados

K("provider_root", "InLines vaults",
  "InLines-Tresore", "Bóvedas de InLines", "Coffres InLines", "Casseforti InLines",
  "InLines-hvelv", "InLines-kvelv", "Cofres do InLines")

K("tab_vaults", "Vaults", "Tresore", "Bóvedas", "Coffres", "Casseforti", "Hvelv", "Kvelv", "Cofres")
K("tab_devices", "Devices", "Geräte", "Dispositivos", "Appareils", "Dispositivi", "Enheter", "Einingar", "Dispositivos")
K("tab_settings", "Settings", "Einstellungen", "Ajustes", "Réglages", "Impostazioni", "Innstillinger", "Innstillingar",
  "Ajustes", "Definições")

K("cancel", "Cancel", "Abbrechen", "Cancelar", "Annuler", "Annulla", "Avbryt", "Avbryt", "Cancelar")
K("close", "Close", "Schließen", "Cerrar", "Fermer", "Chiudi", "Lukk", "Lukk", "Fechar")
K("delete", "Delete", "Löschen", "Eliminar", "Supprimer", "Elimina", "Slett", "Slett", "Apagar", "Eliminar")
K("save", "Save", "Sichern", "Guardar", "Enregistrer", "Salva", "Lagre", "Lagre", "Salvar", "Guardar")
K("done", "Done", "Fertig", "OK", "OK", "Fine", "Ferdig", "Ferdig", "OK")
K("continue_", "Continue", "Weiter", "Continuar", "Continuer", "Continua", "Fortsett", "Hald fram", "Continuar")
K("name", "Name", "Name", "Nombre", "Nom", "Nome", "Navn", "Namn", "Nome")
K("loading", "Loading…", "Wird geladen …", "Cargando…", "Chargement…", "Caricamento…", "Laster inn …",
  "Lastar inn …", "Carregando…", "A carregar…")
K("starting", "Starting…", "Wird gestartet …", "Iniciando…", "Démarrage…", "Avvio…", "Starter …", "Startar …",
  "Iniciando…", "A iniciar…")
K("cannot_start", "InLines cannot start", "InLines kann nicht starten", "InLines no puede iniciarse",
  "InLines ne peut pas démarrer", "InLines non riesce ad avviarsi", "InLines kan ikke starte",
  "InLines kan ikkje starte", "O InLines não consegue iniciar")
K("no_browser", "No app on this device can open this link.",
  "Keine App auf diesem Gerät kann diesen Link öffnen.",
  "Ninguna app de este dispositivo puede abrir este enlace.",
  "Aucune app de cet appareil ne peut ouvrir ce lien.",
  "Nessuna app su questo dispositivo può aprire questo link.",
  "Ingen app på denne enheten kan åpne denne lenken.",
  "Ingen app på denne eininga kan opne denne lenkja.",
  "Nenhum app deste dispositivo consegue abrir este link.",
  "Nenhuma app deste dispositivo consegue abrir esta ligação.")

# Messages shown while InLines runs
K("paired_with", "Paired with %1$s", "Gekoppelt mit %1$s", "Vinculado con %1$s", "Associé à %1$s",
  "Associato a %1$s", "Koblet sammen med %1$s", "Kopla saman med %1$s", "Pareado com %1$s", "Emparelhado com %1$s")
K("conflict_notice",
  "Conflict on %1$s: the other version was saved as “%2$s”. Open the database in SaveKey and choose Merge, or merge it in another KeePass app.",
  "Konflikt bei %1$s: Die andere Version wurde als „%2$s“ gesichert. Öffne die Datenbank in SaveKey und wähle „Zusammenführen“ oder führe sie in einer anderen KeePass-App zusammen.",
  "Conflicto en %1$s: la otra versión se guardó como «%2$s». Abre la base de datos en SaveKey y elige «Combinar», o combínala en otra app de KeePass.",
  "Conflit sur %1$s : l'autre version a été enregistrée sous « %2$s ». Ouvrez la base dans SaveKey et choisissez « Fusionner », ou fusionnez-la dans une autre app KeePass.",
  "Conflitto su %1$s: l'altra versione è stata salvata come «%2$s». Apri il database in SaveKey e scegli «Unisci», oppure uniscila in un'altra app KeePass.",
  "Konflikt i %1$s: Den andre versjonen ble lagret som «%2$s». Åpne databasen i SaveKey og velg «Slå sammen», eller slå dem sammen i en annen KeePass-app.",
  "Konflikt i %1$s: Den andre versjonen vart lagra som «%2$s». Opne databasen i SaveKey og vel «Slå saman», eller slå dei saman i ein annan KeePass-app.",
  "Conflito em %1$s: a outra versão foi salva como “%2$s”. Abra o banco de dados no SaveKey e escolha “Mesclar”, ou mescle-a em outro app do KeePass.",
  "Conflito em %1$s: a outra versão foi guardada como “%2$s”. Abra a base de dados no SaveKey e escolha “Combinar”, ou junte-a noutra app do KeePass.")
K("cannot_read_file", "Cannot read the selected file.", "Die gewählte Datei kann nicht gelesen werden.",
  "No se puede leer el archivo seleccionado.", "Impossible de lire le fichier sélectionné.",
  "Impossibile leggere il file selezionato.", "Kan ikke lese den valgte filen.", "Kan ikkje lese den valde fila.",
  "Não é possível ler o arquivo selecionado.", "Não é possível ler o ficheiro selecionado.")
K("already_in_vault", "%1$s already exists in this vault.", "%1$s ist schon in diesem Tresor.",
  "%1$s ya existe en esta bóveda.", "%1$s existe déjà dans ce coffre.", "%1$s esiste già in questa cassaforte.",
  "%1$s finnes allerede i dette hvelvet.", "%1$s finst alt i dette kvelvet.", "%1$s já existe neste cofre.")
K("bad_file_name", "This file name cannot be used.", "Dieser Dateiname kann nicht verwendet werden.",
  "No se puede usar este nombre de archivo.", "Ce nom de fichier ne peut pas être utilisé.",
  "Questo nome di file non può essere usato.", "Dette filnavnet kan ikke brukes.", "Dette filnamnet kan ikkje brukast.",
  "Este nome de arquivo não pode ser usado.", "Este nome de ficheiro não pode ser usado.")

# Notification of the background service
K("notif_channel", "Background synchronization", "Synchronisierung im Hintergrund",
  "Sincronización en segundo plano", "Synchronisation en arrière-plan", "Sincronizzazione in background",
  "Synkronisering i bakgrunnen", "Synkronisering i bakgrunnen", "Sincronização em segundo plano")
K("notif_channel_desc", "Shown while InLines keeps your vaults synchronized in the background.",
  "Wird angezeigt, während InLines deine Tresore im Hintergrund synchronisiert.",
  "Se muestra mientras InLines mantiene tus bóvedas sincronizadas en segundo plano.",
  "Affichée pendant qu'InLines synchronise vos coffres en arrière-plan.",
  "Visibile mentre InLines mantiene sincronizzate le tue casseforti in background.",
  "Vises mens InLines holder hvelvene dine synkronisert i bakgrunnen.",
  "Visest medan InLines held kvelva dine synkroniserte i bakgrunnen.",
  "Exibida enquanto o InLines mantém seus cofres sincronizados em segundo plano.",
  "Apresentada enquanto o InLines mantém os seus cofres sincronizados em segundo plano.")
K("notif_title", "InLines is synchronizing", "InLines synchronisiert", "InLines está sincronizando",
  "InLines synchronise", "InLines sta sincronizzando", "InLines synkroniserer", "InLines synkroniserer",
  "O InLines está sincronizando", "O InLines está a sincronizar")
K("notif_ready", "Ready to synchronize your vaults", "Bereit, deine Tresore zu synchronisieren",
  "Listo para sincronizar tus bóvedas", "Prêt à synchroniser vos coffres", "Pronto a sincronizzare le tue casseforti",
  "Klar til å synkronisere hvelvene dine", "Klar til å synkronisere kvelva dine",
  "Pronto para sincronizar seus cofres", "Pronto para sincronizar os seus cofres")
K("notif_waiting", "Waiting for your devices", "Wartet auf deine Geräte", "Esperando a tus dispositivos",
  "En attente de vos appareils", "In attesa dei tuoi dispositivi", "Venter på enhetene dine",
  "Ventar på einingane dine", "Aguardando seus dispositivos", "À espera dos seus dispositivos")
K("notif_connected", "%1$d of %2$d devices connected", "%1$d von %2$d Geräten verbunden",
  "%1$d de %2$d dispositivos conectados", "%1$d appareils connectés sur %2$d", "%1$d di %2$d dispositivi connessi",
  "%1$d av %2$d enheter tilkoblet", "%1$d av %2$d einingar tilkopla", "%1$d de %2$d dispositivos conectados",
  "%1$d de %2$d dispositivos ligados")
