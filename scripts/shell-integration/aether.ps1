# Intégration shell AETHER pour PowerShell (7 et Windows PowerShell 5.1).
# Envoie au terminal le dossier courant (OSC 9;9) et le code de sortie de la
# dernière commande (OSC 133;D), affichés dans la barre d'état.
#
# Installation : ajoutez cette ligne à votre profil ($PROFILE) :
#   . "C:\chemin\vers\Aether-Terminal\scripts\shell-integration\aether.ps1"
# Le script ne fait rien hors d'Aether.

if ($env:TERM_PROGRAM -ne 'Aether') { return }
if ($Global:__AetherIntegrationLoaded) { return }
$Global:__AetherIntegrationLoaded = $true
$Global:__AetherOriginalPrompt = $function:prompt

function Global:prompt {
    $succeeded = $?
    $code = 0
    if (-not $succeeded) {
        $code = if ($null -ne $Global:LASTEXITCODE -and $Global:LASTEXITCODE -ne 0) { $Global:LASTEXITCODE } else { 1 }
    }
    $esc = [char]27
    $bel = [char]7
    $sequence = "$esc]133;D;$code$bel"
    $location = $ExecutionContext.SessionState.Path.CurrentLocation
    if ($location.Provider.Name -eq 'FileSystem') {
        $sequence += "$esc]9;9;`"$($location.ProviderPath)`"$bel"
    }
    $sequence + (& $Global:__AetherOriginalPrompt)
}
