/* FMT001 — the same format name defined in two places. Whichever PROC FORMAT
   runs last wins, so the values a table shows depend on run order rather than
   on the spec. Hard to find by reading, because each file looks correct. */
proc format;
   value $sexf
      "M" = "Male"
      "F" = "Female";
run;
