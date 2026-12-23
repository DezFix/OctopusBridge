# OctopusBridge: подключает перевод. Файл создаёт программа, его можно удалить.
init 999 python:
    try:
        import ob_octopus_hook
        ob_octopus_hook.start()
    except Exception:
        pass
