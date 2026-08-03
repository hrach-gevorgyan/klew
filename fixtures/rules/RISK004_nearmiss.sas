/*----------------------------------------------------------------------------
  NEAR-MISS — just as old and just as complex, and documented. RISK004 needs
  all three: an old program someone explained is not the problem. The problem
  is an old, complex program nobody currently has in mind.
  ----------------------------------------------------------------------------*/
data work.derived;
   set sdtm.ae;
   /* Grades follow the SAP severity table. */
   if aesev = "MILD" and trtemfl = "Y" then grade = 1;
   else if aesev = "MODERATE" and trtemfl = "Y" then grade = 2;
   /* Severe and above are reportable within 24 hours. */
   else if aesev = "SEVERE" and trtemfl = "Y" then grade = 3;
   else if aesev = "LIFE THREATENING" or aeser = "Y" then grade = 4;
   /* Fatal outcomes take precedence over severity. */
   else if aeout = "FATAL" or aesdth = "Y" then grade = 5;
   else if aerel = "RELATED" and aeser = "Y" then grade = 6;
   else grade = 0;
run;
