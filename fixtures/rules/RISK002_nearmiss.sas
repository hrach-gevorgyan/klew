/*----------------------------------------------------------------------------
  NEAR-MISS — exactly as complex as the trigger, and documented. RISK002
  requires BOTH conditions: complexity alone is not a defect, and a rule that
  fired on it would flag every genuinely intricate derivation in the study.
  ----------------------------------------------------------------------------*/
data work.derived;
   set sdtm.ae;

   /* Grades follow the SAP's severity table, in order of precedence. */
   if aesev = "MILD" and trtemfl = "Y" then grade = 1;
   else if aesev = "MODERATE" and trtemfl = "Y" then grade = 2;
   /* Severe and above are reportable within 24 hours. */
   else if aesev = "SEVERE" and trtemfl = "Y" then grade = 3;
   else if aesev = "LIFE THREATENING" or aeser = "Y" then grade = 4;
   /* Fatal outcomes take precedence over the severity field. */
   else if aeout = "FATAL" or aesdth = "Y" then grade = 5;
   else if aerel = "RELATED" and aeser = "Y" then grade = 6;
   /* Withdrawal is graded separately from severity. */
   else if aeacn = "DRUG WITHDRAWN" or aeacnoth = "Y" then grade = 7;
   else if astdt > trtsdt and aendt < trtedt then grade = 8;
   /* Missing dates cannot be graded and are reviewed by hand. */
   else if astdt = . or aendt = . then grade = 9;
   else grade = 0;
run;
