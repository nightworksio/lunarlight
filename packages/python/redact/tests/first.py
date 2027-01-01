from lunarlight.redact import Redactor
from lunarlight.secret import Secret

password = Secret("hunter2")
print(password)  # [REDACTED]

redactor = Redactor(known=[password])
print(redactor.text("login failed for hunter2"))  # login failed for [REDACTED]
